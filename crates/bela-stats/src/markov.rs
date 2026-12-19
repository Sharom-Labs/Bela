//! Markov-chain matrix analysis, shared by graph and stationary methods.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::DetContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{StatsClass as C, class_of};
use crate::expr::{Compound, Context, Expr, Node};
use crate::matrix_data::Matrix;
use crate::matrix_node as immutable;
use crate::{Error, Result};
use bela_matrices::expressions as me;

pub mod expectation;
pub mod graph;
pub mod logic;
pub mod preprocess;
pub mod query;
pub mod stationary;
pub mod symbolic;
pub mod transition;

pub(crate) fn state(ctx: &Context, p: &Expr, index: usize) -> Result<Expr> {
    let states = &p.args()[1];
    if matches!(states.node(), Node::Compound(Compound::Range, _)) {
        ctx.range_getitem(states, index as i64)
    } else {
        states
            .args()
            .get(index)
            .cloned()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))
    }
}

pub(crate) fn matrix(p: &Expr) -> Result<Matrix> {
    if me::is(&p.args()[2], me::MatClass::MatrixSymbol) {
        return Err(Error::NotImplemented(
            "Cannot perform the operation with a symbolic matrix.".into(),
        ));
    }
    immutable::to_matrix(&p.args()[2])
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovContext {
    /// `decompose`: recurrent states first, preserving Tarjan component order.
    fn markov_decompose(&self, p: &Expr) -> Result<(Vec<Expr>, Expr, Expr, Expr)>;
    fn markov_canonical_form(&self, p: &Expr) -> Result<(Vec<Expr>, Expr)>;
    fn markov_fundamental_matrix(&self, p: &Expr) -> Result<Expr>;
    /// Scalar/matrix analysis methods whose public result is one expression.
    fn markov_analysis(&self, p: &Expr, method: &str) -> Result<Expr>;
    /// DiscreteMarkovChain.sample's lazy validation and state ordering.
    fn markov_sampling_data(&self, p: &Expr) -> Result<(Vec<Expr>, Vec<Vec<Expr>>)>;
    fn markov_absorbing_state(&self, p: &Expr, state: &Expr) -> Result<Option<bool>>;
    /// Continuous chains return None for a missing generator (normally the
    /// constructor has already replaced it by a symbolic matrix).
    fn markov_is_continuous(&self, p: &Expr) -> bool;
}

impl MarkovContext for crate::Context {
    fn markov_decompose(&self, p: &Expr) -> Result<(Vec<Expr>, Expr, Expr, Expr)> {
        let m = matrix(p)?;
        let classes = self.markov_class_indices(p)?;
        let mut recurrent = vec![];
        let mut transient = vec![];
        for (indices, recur, _) in classes {
            if recur {
                recurrent.extend(indices);
            } else {
                transient.extend(indices);
            }
        }
        let states = recurrent
            .iter()
            .chain(&transient)
            .map(|i| state(self, p, *i))
            .collect::<Result<Vec<_>>>()?;
        let index_of = self.markov_index_of(p)?;
        let remap = |indices: &[usize]| -> Result<Vec<usize>> {
            indices
                .iter()
                .map(|i| {
                    let label = state(self, p, *i)?;
                    index_of
                        .iter()
                        .find(|(s, _)| s == &label)
                        .map(|(_, i)| *i)
                        .ok_or(Error::KeyExpr(label))
                })
                .collect()
        };
        let recurrent = remap(&recurrent)?;
        let transient = remap(&transient)?;
        let slice = |rows: &[usize], cols: &[usize]| {
            immutable::from_matrix(
                self,
                &Matrix::new(
                    rows.len(),
                    cols.len(),
                    rows.iter()
                        .flat_map(|i| cols.iter().map(|j| m.get(*i, *j).clone()))
                        .collect(),
                ),
            )
        };
        let a = slice(&recurrent, &recurrent);
        let b = slice(&transient, &recurrent);
        let c = slice(&transient, &transient);
        Ok((states, a, b, c))
    }
    fn markov_canonical_form(&self, p: &Expr) -> Result<(Vec<Expr>, Expr)> {
        let (states, a, b, c) = self.markov_decompose(p)?;
        let (a, b, c) = (
            immutable::to_matrix(&a)?,
            immutable::to_matrix(&b)?,
            immutable::to_matrix(&c)?,
        );
        let n = a.rows + c.rows;
        let mut m = Matrix::zeros(self, n, n);
        for i in 0..n {
            for j in 0..n {
                let value = if i < a.rows {
                    if j < a.cols {
                        a.get(i, j).clone()
                    } else {
                        self.zero()
                    }
                } else if j < a.cols {
                    b.get(i - a.rows, j).clone()
                } else {
                    c.get(i - a.rows, j - a.cols).clone()
                };
                m.set(i, j, value);
            }
        }
        Ok((states, immutable::from_matrix(self, &m)))
    }
    fn markov_fundamental_matrix(&self, p: &Expr) -> Result<Expr> {
        let (_, _, _, q) = self.markov_decompose(p)?;
        let q = immutable::to_matrix(&q)?;
        let a = if q.rows > 0 {
            self.matrix_sub(&Matrix::eye(self, q.rows), &q)
        } else {
            let t = matrix(p)?;
            let w = immutable::to_matrix(&self.markov_stationary(p, false)?)?;
            let ww = Matrix::new(
                t.rows,
                t.cols,
                (0..t.rows).flat_map(|_| w.data.iter().cloned()).collect(),
            );
            self.matrix_add(&self.matrix_sub(&Matrix::eye(self, t.rows), &t), &ww)
        };
        if self.matrix_det(&a, crate::matrix_data::DetMethod::Bareiss)? == self.zero() {
            return Err(Error::InvalidArgument(
                "The fundamental matrix doesn't exist.".into(),
            ));
        }
        Ok(immutable::from_matrix(self, &self.matrix_inv(&a)?))
    }
    fn markov_analysis(&self, p: &Expr, method: &str) -> Result<Expr> {
        match method {
            "is_regular" | "is_ergodic" => {
                let classes = self.markov_class_indices(p)?;
                Ok(self
                    .boolean(classes.len() == 1 && (method == "is_ergodic" || classes[0].2 == 1)))
            }
            "is_absorbing_chain" => {
                let (_, a, _, _) = self.markov_decompose(p)?;
                let a = immutable::to_matrix(&a)?;
                Ok(self.boolean(a.rows > 0 && a == Matrix::eye(self, a.rows)))
            }
            "fundamental_matrix" => self.markov_fundamental_matrix(p),
            "absorbing_probabilities" => {
                let (_, _, r, _) = self.markov_decompose(p)?;
                let n = self.markov_fundamental_matrix(p)?;
                me::ops::mul(&n, &r)
            }
            _ => Err(Error::Attribute(format!(
                "unknown Markov analysis method {method}"
            ))),
        }
    }
    fn markov_sampling_data(&self, p: &Expr) -> Result<(Vec<Expr>, Vec<Vec<Expr>>)> {
        if !me::is(&p.args()[2], me::MatClass::ImmutableDenseMatrix) {
            return Err(Error::InvalidArgument(
                "Transition Matrix must be provided for sampling".into(),
            ));
        }
        let names = if matches!(p.args()[1].node(), Node::Compound(Compound::Tuple, _)) {
            self.set_elements(&self.finite_set(p.args()[1].args().to_vec(), true)?)?
        } else {
            self.set_elements(&p.args()[1])?
        };
        let m = immutable::to_matrix(&p.args()[2])?;
        Ok((names, (0..m.rows).map(|i| m.row(i).to_vec()).collect()))
    }
    fn markov_absorbing_state(&self, p: &Expr, state: &Expr) -> Result<Option<bool>> {
        let t = &p.args()[2];
        if !me::is(t, me::MatClass::ImmutableDenseMatrix) {
            return Ok(None);
        }
        let rows = me::shape(t)?.0;
        let lt = self.relational(Compound::StrictLessThan, state, &rows)?;
        if lt == self.boolean(false) {
            return Ok(None);
        }
        if lt != self.boolean(true) {
            return Err(Error::Type(format!(
                "cannot determine truth value of Relational: {lt}"
            )));
        }
        let entry = me::matexpr::getitem(t, state, state)?;
        Ok(Some(entry == self.one()))
    }
    fn markov_is_continuous(&self, p: &Expr) -> bool {
        class_of(p) == Some(C::ContinuousMarkovChain)
    }
}
