//! MarkovProcess.expectation: sum the substituted expression over states.
use super::preprocess::MarkovPreprocessLocalContextInternal as _;
use super::query::indexed;
use crate::expr::{Compound, Expr, Node};
use crate::metadata::StatsClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::random_symbols;
use crate::{Error, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovExpectationContextInternal {
    fn markov_expectation(
        &self,
        p: &Expr,
        expr: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
}

impl MarkovExpectationContextInternal for crate::Context {
    fn markov_expectation(
        &self,
        p: &Expr,
        expr: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let info = self.markov_preprocess(p, given, evaluate)?;
        if info.insufficient {
            let mut args = vec![expr.clone()];
            if let Some(g) = info.given {
                args.push(g);
            }
            return self.stats_new(C::Expectation, args);
        }
        let mut condition = info.given.unwrap();
        let rvs = random_symbols(expr);
        if crate::build::matching::is_expr(expr)
            && matches!(condition.node(), Node::Compound(Compound::Equality, _))
            && rvs.len() == 1
        {
            condition = self.markov_replace_with_index(p, &condition)?;
            let states = self.markov_replace_with_index(p, &info.states)?;
            let rv = &rvs[0];
            let a = condition.args();
            let (given_rv, given_state) = if indexed(&a[0]) {
                (&a[0], &a[1])
            } else {
                (&a[1], &a[0])
            };
            let member = self.set_contains(&states, given_state)?;
            if member == self.boolean(false) {
                return Err(Error::InvalidArgument(format!(
                    "{given_state} state is not in the state space."
                )));
            }
            if member != self.boolean(true) {
                return Err(Error::Type(format!("did not evaluate to a bool: {member}")));
            }
            let key = self.markov_key(rv)?;
            if self.markov_truth(&self.relational(
                Compound::StrictLessThan,
                &key,
                &self.markov_key(given_rv)?,
            )?)? {
                return Err(Error::InvalidArgument(format!(
                    "Incorrect given condition is given, expectation time {key} < time {key}"
                )));
            }
            let class = if self.markov_is_continuous(p) {
                C::GeneratorMatrixOf
            } else {
                C::TransitionMatrixOf
            };
            let mat_of = self.stats_new(class, vec![p.clone(), info.matrix])?;
            let state_of =
                self.stats_new(C::StochasticStateSpaceOf, vec![p.clone(), states.clone()])?;
            let cond = self.and_or(true, vec![condition, mat_of, state_of])?;
            let mut values = vec![];
            for s in self.set_elements(&states)? {
                let eq = self.relational(Compound::Equality, rv, &s)?;
                let probability = self.markov_probability(p, &eq, Some(&cond), true)?;
                let index = self.int_of(&s)?;
                let label = super::state(self, p, index as usize)?;
                values.push(self.op_mul(&probability, &self.subs(expr, rv, &label)?));
            }
            return Ok(self.op_sum(values));
        }
        Err(Error::NotImplemented(format!(
            "Mechanism for handling ({expr}, {condition}) queries hasn't been implemented yet."
        )))
    }
}
