//! MarkovProcess._symbolic_probability: Piecewise time ordering and Sum.
use super::preprocess::relational;
use super::query::indexed;
use crate::expr::{Compound, Expr, Func, Node};
use crate::matrix_node as immutable;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use bela_matrices::expressions as me;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovSymbolicContextInternal {
    fn markov_symbolic_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: &Expr,
        rvs: &[Expr],
        minimum: &Expr,
    ) -> Result<Expr>;
}

impl MarkovSymbolicContextInternal for crate::Context {
    fn markov_symbolic_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: &Expr,
        rvs: &[Expr],
        minimum: &Expr,
    ) -> Result<Expr> {
        if !relational(condition) {
            return self.markov_probability_node(condition, Some(given));
        }
        if !relational(given) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'lhs'",
                crate::order::class_name(given)
            )));
        }
        let ga = given.args();
        let current = if indexed(&ga[0]) { &ga[1] } else { &ga[0] };
        let a = condition.args();
        let next = if indexed(&a[0]) { &a[1] } else { &a[0] };
        let rv = rvs
            .first()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let time = self.markov_key(rv)?;
        let previous = self.markov_key(minimum)?;
        let forward = self.relational(Compound::StrictGreaterThan, &time, &previous)?;
        let Node::Compound(k, _) = condition.node() else {
            unreachable!()
        };
        if matches!(k, Compound::Equality | Compound::Unequality) {
            let delta = self.sub(&time, &previous)?;
            // The source symbolic helper deliberately uses the chain's stored
            // matrix, rather than the preprocessed override.
            let matrix = if self.markov_is_continuous(p) {
                let arg = me::ops::mul(&p.args()[2], &delta)?;
                if me::is_explicit(&arg) {
                    immutable::from_matrix(self, &self.matrix_exp(&immutable::to_matrix(&arg)?)?)
                } else {
                    self.func(Func::Exp, &[arg])?
                }
            } else {
                self.markov_power(&p.args()[2], &delta)?
            };
            if !me::is_matrix(&matrix) {
                return Err(Error::Type(format!(
                    "'{}' object is not subscriptable",
                    crate::order::class_name(&matrix)
                )));
            }
            let entry = me::matexpr::getitem(&matrix, current, next)?;
            let probability = if *k == Compound::Equality {
                entry
            } else {
                self.sub(&self.one(), &entry)?
            };
            return self.piecewise_new(
                vec![
                    (probability, forward),
                    (
                        self.markov_probability_node(condition, None)?,
                        self.boolean(true),
                    ),
                ],
                true,
            );
        }
        let upper = if matches!(k, Compound::GreaterThan | Compound::StrictLessThan) {
            self.zero()
        } else {
            self.one()
        };
        let greater = matches!(k, Compound::GreaterThan | Compound::StrictGreaterThan);
        let dummy = self.dummy(Some("k"), &[], None)?;
        let target = if indexed(&a[0]) { &a[0] } else { &a[1] };
        let equality = self.relational(Compound::Equality, target, &dummy)?;
        let states = if matches!(p.args()[1].node(), Node::Compound(Compound::Tuple, _)) {
            self.finite_set(p.args()[1].args().to_vec(), true)?
        } else {
            p.args()[1].clone()
        };
        let limit = self.tuple_(vec![
            dummy,
            self.add([next.clone(), upper])?,
            self.set_sup(&states)?,
        ]);
        let sum = self.limits_new(
            Compound::Sum,
            &self.markov_probability(p, &equality, Some(given), true)?,
            &[limit],
            1,
        )?;
        let result = if greater {
            sum
        } else {
            self.sub(&self.one(), &sum)?
        };
        self.piecewise_new(
            vec![
                (result, forward),
                (
                    self.markov_probability_node(&equality, None)?,
                    self.boolean(true),
                ),
            ],
            true,
        )
    }
}
