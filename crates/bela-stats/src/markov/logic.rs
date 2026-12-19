//! Not/And/Or and two-random-indexed-symbol Markov queries.
use super::preprocess::{Information, relational};
use super::query::atoms;
use crate::expr::{Compound, Expr, Node};
use crate::metadata::StatsClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
#[allow(unused_imports)]
use bela_sets::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovLogicContextInternal {
    fn markov_pair_probability(&self, p: &Expr, condition: &Expr, given: &Expr) -> Result<Expr>;
    fn markov_state_elements(&self, p: &Expr) -> Result<Vec<Expr>>;
}

impl MarkovLogicContextInternal for crate::Context {
    fn markov_pair_probability(&self, p: &Expr, condition: &Expr, given: &Expr) -> Result<Expr> {
        let a = condition.args();
        let mut rv = [a[0].clone(), a[1].clone()];
        let Node::Compound(mut k, _) = condition.node().clone() else {
            unreachable!()
        };
        if self.markov_truth(&self.relational(
            Compound::StrictLessThan,
            &self.markov_key(&rv[0])?,
            &self.markov_key(&rv[1])?,
        )?)? {
            rv.swap(0, 1);
            k = match k {
                Compound::StrictGreaterThan => Compound::StrictLessThan,
                Compound::StrictLessThan => Compound::StrictGreaterThan,
                Compound::GreaterThan => Compound::LessThan,
                Compound::LessThan => Compound::GreaterThan,
                k => k,
            };
        }
        let n = self.markov_state_elements(p)?.len();
        let eq = |rv: &Expr, i: usize| self.relational(Compound::Equality, rv, &self.int(i as i64));
        let mut sum = self.zero();
        if matches!(k, Compound::Equality | Compound::Unequality) {
            for i in 0..n {
                let early = eq(&rv[1], i)?;
                let product = self.op_mul(
                    &self.markov_probability(p, &eq(&rv[0], i)?, Some(&early), true)?,
                    &self.markov_probability(p, &early, Some(given), true)?,
                );
                sum = self.op_add(&sum, &product);
            }
            return if k == Compound::Equality {
                Ok(sum)
            } else {
                self.sub(&self.one(), &sum)
            };
        }
        let upper = usize::from(matches!(
            k,
            Compound::GreaterThan | Compound::StrictLessThan
        ));
        for i in 0..n {
            if i <= n / 2 {
                for j in 0..i + upper {
                    let conditional =
                        self.markov_probability(p, &eq(&rv[0], i)?, Some(&eq(&rv[1], j)?), true)?;
                    let prior = self.markov_probability(p, &eq(&rv[1], j)?, Some(given), true)?;
                    sum = self.op_add(&sum, &self.op_mul(&conditional, &prior));
                }
            } else {
                sum = self.op_add(
                    &sum,
                    &self.markov_probability(p, &eq(&rv[0], i)?, Some(given), true)?,
                );
                for j in i + upper..n {
                    let conditional =
                        self.markov_probability(p, &eq(&rv[0], i)?, Some(&eq(&rv[1], j)?), true)?;
                    let prior = self.markov_probability(p, &eq(&rv[1], j)?, Some(given), true)?;
                    sum = self.op_sub(&sum, &self.op_mul(&conditional, &prior));
                }
            }
        }
        if matches!(k, Compound::GreaterThan | Compound::StrictGreaterThan) {
            Ok(sum)
        } else {
            self.sub(&self.one(), &sum)
        }
    }
    fn markov_state_elements(&self, p: &Expr) -> Result<Vec<Expr>> {
        let s = &p.args()[1];
        if matches!(s.node(), Node::Compound(Compound::Tuple, _)) {
            Ok(s.args().to_vec())
        } else {
            self.set_elements(s)
        }
    }
}

pub(super) trait MarkovLogicLocalContextInternal {
    fn markov_logical_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
        info: &Information,
    ) -> Result<Expr>;
}

impl MarkovLogicLocalContextInternal for crate::Context {
    fn markov_logical_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
        info: &Information,
    ) -> Result<Expr> {
        if let Node::Compound(Compound::Not, a) = condition.node() {
            return self.sub(
                &self.one(),
                &self.markov_probability(p, &a[0], given, evaluate)?,
            );
        }
        if let Node::Compound(Compound::Or, a) = condition.node() {
            let values = a
                .iter()
                .map(|expr| self.markov_probability(p, expr, given, evaluate))
                .collect::<Result<Vec<_>>>()?;
            return Ok(self.op_sum(values));
        }
        if let Node::Compound(Compound::And, clauses) = condition.node() {
            let mut later = vec![];
            let mut grouped: Vec<(Expr, Expr)> = vec![];
            for clause in clauses {
                if relational(clause) {
                    let ris = atoms(clause)
                        .first()
                        .cloned()
                        .ok_or_else(|| Error::Index("list index out of range".into()))?;
                    if let Some((_, value)) = grouped.iter_mut().find(|(r, _)| r == &ris) {
                        *value = self.and_or(true, vec![value.clone(), clause.clone()])?;
                    } else {
                        grouped.push((ris, clause.clone()));
                    }
                } else {
                    later.push(clause.clone());
                }
            }
            for (ris, value) in &mut grouped {
                let set =
                    self.set_intersection(vec![self.as_set(value)?, info.states.clone()], true)?;
                if self.set_elements(&set)?.is_empty() {
                    return Ok(self.zero());
                }
                *value = self.set_as_relational(&set, ris)?;
            }
            for i in 1..grouped.len() {
                let mut j = i;
                while j > 0
                    && self.markov_truth(&self.relational(
                        Compound::StrictLessThan,
                        &self.markov_key(&grouped[j].0)?,
                        &self.markov_key(&grouped[j - 1].0)?,
                    )?)?
                {
                    grouped.swap(j, j - 1);
                    j -= 1;
                }
            }
            let first = grouped
                .first()
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            let mut product = self.markov_probability(p, &first.1, given, evaluate)?;
            for i in 1..grouped.len() {
                let (ris, condition) = &grouped[i];
                if !matches!(condition.node(), Node::Compound(Compound::Equality, _)) {
                    return Err(Error::InvalidArgument(format!(
                        "The process is in multiple states at {ris}, unable to determine the probability."
                    )));
                }
                let matrix_class = if self.markov_is_continuous(p) {
                    C::GeneratorMatrixOf
                } else {
                    C::TransitionMatrixOf
                };
                let matrix_of =
                    self.stats_new(matrix_class, vec![p.clone(), info.matrix.clone()])?;
                let state_of = self.stats_new(
                    C::StochasticStateSpaceOf,
                    vec![p.clone(), info.states.clone()],
                )?;
                let g = self.and_or(true, vec![grouped[i - 1].1.clone(), matrix_of, state_of])?;
                product = self.op_mul(
                    &product,
                    &self.markov_probability(p, condition, Some(&g), evaluate)?,
                );
            }
            for expr in later {
                product = self.op_mul(
                    &product,
                    &self.markov_probability(p, &expr, given, evaluate)?,
                );
            }
            return Ok(product);
        }
        Err(Error::NotImplemented(format!(
            "Mechanism for handling ({condition}, {}) queries hasn't been implemented yet.",
            given
                .map(ToString::to_string)
                .unwrap_or_else(|| "None".into())
        )))
    }
}
