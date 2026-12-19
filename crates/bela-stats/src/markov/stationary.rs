//! SymPy's stationary_distribution and continuous limiting_distribution.
use crate::expr::{Compound, Expr};
use crate::matrix_data::Matrix;
use crate::matrix_node as immutable;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use std::collections::BTreeSet;
use bela_matrices::expressions as me;
#[allow(unused_imports)]
use bela_sets::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovStationaryContext {
    fn markov_stationary(&self, p: &Expr, condition_set: bool) -> Result<Expr>;
}

impl MarkovStationaryContext for crate::Context {
    fn markov_stationary(&self, p: &Expr, condition_set: bool) -> Result<Expr> {
        let continuous = self.markov_is_continuous(p);
        let t = &p.args()[2];
        let n = me::shape(t)?.0;
        if !continuous && n == self.zero() {
            return Ok(immutable::from_matrix(self, &Matrix::new(1, 0, vec![])));
        }
        if me::is(t, me::MatClass::MatrixSymbol) {
            let wm = me::matexpr::symbol(self, &self.str_atom("wm"), &self.one(), &n)?;
            let product = me::ops::mul(&wm, t)?;
            let eq = self.relational(Compound::Equality, &product, &wm)?;
            return if condition_set && !continuous {
                self.condition_set(&wm, &eq, &self.set_singleton(Compound::UniversalSet))
            } else {
                self.lambda_new(&self.tuple_(vec![wm, t.clone()]), &eq)
            };
        }
        let t = immutable::to_matrix(t)?;
        let (a, b, variables) = if continuous {
            let w = self.symbol("w");
            let variables = (0..t.rows)
                .map(|i| self.indexed(&w, &self.int(i as i64)))
                .collect::<Result<Vec<_>>>()?;
            let mut a = t.transpose();
            a.data.extend((0..t.rows).map(|_| self.one()));
            a.rows += 1;
            let mut b = vec![self.zero(); t.rows];
            b.push(self.one());
            (a, b, variables)
        } else {
            let mut a = self.matrix_sub(&t, &Matrix::eye(self, t.rows)).transpose();
            for j in 0..a.cols {
                a.setitem(self, 0, j, self.one());
            }
            let mut b = vec![self.zero(); t.rows];
            b[0] = self.one();
            let variables = (0..t.rows)
                .map(|_| self.dummy(None, &[], None))
                .collect::<Result<Vec<_>>>()?;
            (a, b, variables)
        };
        let equations = (0..a.rows)
            .map(|i| {
                let mut terms = vec![];
                for (j, v) in variables.iter().enumerate() {
                    if !crate::matrix_data::falsy(a.get(i, j)) {
                        terms.push(self.mul_(vec![a.get(i, j).clone(), v.clone()]));
                    }
                }
                terms.push(self.neg_(&b[i]));
                self.add_(terms)
            })
            .collect::<Vec<_>>();
        let mut solution = crate::ext::solve::linsolve_eqs(self, &equations, &variables)?
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        if !continuous {
            // linsolve((A,b)) generates anonymous unknowns, then renames just
            // the free ones using uniquely_named_symbol('tau', (A,b)).
            let names: BTreeSet<String> = a
                .data
                .iter()
                .chain(&b)
                .flat_map(|x| self.free_symbols(x))
                .map(|x| {
                    crate::display::to_str(&x)
                        .trim_end_matches(|c: char| c.is_ascii_digit())
                        .to_owned()
                })
                .collect();
            let mut name = "tau".to_owned();
            while names.contains(&name) {
                let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
                let suffix = &name[stem.len()..];
                let next = if suffix.is_empty() {
                    0
                } else {
                    suffix.parse::<usize>().unwrap() + 1
                };
                name = format!("{stem}{next}");
            }
            let free = solution
                .iter()
                .flat_map(|x| self.free_symbols(x))
                .collect::<crate::hash::ExprSet>();
            let mut substitutions = vec![];
            for v in &variables {
                if free.contains(v) {
                    substitutions.push((
                        v.clone(),
                        self.symbol(&format!("{name}{}", substitutions.len())),
                    ));
                }
            }
            for x in &mut solution {
                for (v, new) in &substitutions {
                    *x = self.subs(x, v, new)?;
                }
            }
        }
        Ok(immutable::from_matrix(
            self,
            &Matrix::new(1, solution.len(), solution),
        ))
    }
}
