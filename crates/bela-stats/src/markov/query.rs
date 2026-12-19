//! MarkovProcess.probability: preprocessing and the relational query path.
use super::logic::MarkovLogicLocalContextInternal as _;
use super::preprocess::{Information, MarkovPreprocessLocalContextInternal as _, relational};
use crate::expr::{Compound, Expr, Node};
use crate::metadata::StatsClass as C;
use crate::metadata::class_of;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use bela_matrices::expressions as me;

pub(super) fn indexed(e: &Expr) -> bool {
    class_of(e) == Some(C::RandomIndexedSymbol)
}
pub(super) fn atoms(e: &Expr) -> Vec<Expr> {
    let mut result = vec![];
    for x in crate::traverse::post_order(std::slice::from_ref(e)) {
        if indexed(&x) && !result.contains(&x) {
            result.push(x);
        }
    }
    result
}
pub(super) fn symbolic(e: &Expr) -> bool {
    crate::lambda::is_symbol_like(e)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovQueryContextInternal {
    fn markov_truth(&self, e: &Expr) -> Result<bool>;
    fn markov_key(&self, rv: &Expr) -> Result<Expr>;
    fn markov_probability_node(&self, condition: &Expr, given: Option<&Expr>) -> Result<Expr>;
    fn markov_power(&self, matrix: &Expr, delta: &Expr) -> Result<Expr>;
    fn markov_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
}

impl MarkovQueryContextInternal for crate::Context {
    fn markov_truth(&self, e: &Expr) -> Result<bool> {
        if e == &self.boolean(true) {
            return Ok(true);
        }
        if e == &self.boolean(false) {
            return Ok(false);
        }
        Err(Error::Type(format!(
            "cannot determine truth value of Relational: {e}"
        )))
    }
    fn markov_key(&self, rv: &Expr) -> Result<Expr> {
        self.ris_key(rv).ok_or_else(|| {
            Error::Attribute(format!(
                "'{}' object has no attribute 'key'",
                crate::order::class_name(rv)
            ))
        })
    }
    fn markov_probability_node(&self, condition: &Expr, given: Option<&Expr>) -> Result<Expr> {
        let mut args = vec![condition.clone()];
        if let Some(g) = given {
            args.push(g.clone());
        }
        self.stats_new(C::Probability, args)
    }
    fn markov_power(&self, matrix: &Expr, delta: &Expr) -> Result<Expr> {
        me::ops::binary(me::ops::Op::Pow, matrix, delta)?
            .ok_or_else(|| Error::Type("invalid matrix power".into()))
    }
    fn markov_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let info = self.markov_preprocess(p, given, evaluate)?;
        let rvs = atoms(condition);
        let is_symbolic = rvs
            .iter()
            .any(|r| self.ris_key(r).is_some_and(|k| symbolic(&k)));
        if info.insufficient {
            return self.markov_probability_node(condition, info.given.as_ref());
        }
        let transition = if self.markov_is_continuous(p) {
            self.markov_transition(Some(&info.matrix))?.unwrap()
        } else {
            info.matrix.clone()
        };
        let condition = self.markov_replace_with_index(p, condition)?;
        let given = given
            .map(|g| self.markov_replace_with_index(p, g))
            .transpose()?;
        let new_given = self.markov_replace_with_index(p, info.given.as_ref().unwrap())?;
        if relational(&condition) {
            let Some(minimum) = atoms(&new_given).into_iter().next() else {
                return self.markov_probability_node(&condition, None);
            };
            for r in &rvs {
                let (gkey, key) = (self.markov_key(&minimum)?, self.markov_key(r)?);
                if symbolic(&gkey) || symbolic(&key) {
                    continue;
                }
                if self.markov_truth(&self.relational(
                    Compound::StrictGreaterThan,
                    &gkey,
                    &key,
                )?)? {
                    return self.markov_probability_node(&condition, None);
                }
            }
            if is_symbolic {
                return self.markov_symbolic_probability(p, &condition, &new_given, &rvs, &minimum);
            }
            if rvs.len() > 1 {
                return self.markov_pair_probability(p, &condition, &new_given);
            }
            let rv = rvs
                .first()
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            return self.markov_single_probability(
                p,
                &condition,
                &new_given,
                rv,
                &minimum,
                &transition,
                &info,
            );
        }
        self.markov_logical_probability(p, &condition, given.as_ref(), evaluate, &info)
    }
}

trait MarkovQueryLocalContextInternal {
    fn markov_single_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: &Expr,
        rv: &Expr,
        minimum: &Expr,
        transition: &Expr,
        info: &Information,
    ) -> Result<Expr>;
}

impl MarkovQueryLocalContextInternal for crate::Context {
    // mirrors SymPy's signature
    fn markov_single_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: &Expr,
        rv: &Expr,
        minimum: &Expr,
        transition: &Expr,
        info: &Information,
    ) -> Result<Expr> {
        let clauses = if matches!(given.node(), Node::Compound(Compound::And, _)) {
            given.args().to_vec()
        } else {
            vec![given.clone()]
        };
        let mut states = self.as_set(condition)?;
        let mut probabilities: Vec<(Expr, Expr)> = vec![];
        let mut gstate = None;
        for clause in &clauses {
            if !crate::traverse::post_order(std::slice::from_ref(clause)).contains(minimum) {
                continue;
            }
            if !relational(clause) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'lhs'",
                    crate::order::class_name(clause)
                )));
            }
            let a = clause.args();
            if crate::traverse::post_order(std::slice::from_ref(clause))
                .into_iter()
                .any(|x| class_of(&x) == Some(C::Probability))
            {
                let (prob, gp) = if class_of(&a[0]) == Some(C::Probability) {
                    (&a[1], &a[0])
                } else {
                    (&a[0], &a[1])
                };
                let gr = gp
                    .args()
                    .first()
                    .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
                let gset =
                    self.set_intersection(vec![self.as_set(gr)?, info.states.clone()], true)?;
                gstate = Some(
                    self.set_elements(&gset)?
                        .first()
                        .cloned()
                        .ok_or_else(|| Error::Index("list index out of range".into()))?,
                );
                if let Some((_, v)) = probabilities.iter_mut().find(|(s, _)| s == &gset) {
                    *v = prob.clone();
                } else {
                    probabilities.push((gset, prob.clone()));
                }
            } else {
                let (r, s) = if indexed(&a[0]) {
                    (&a[0], &a[1])
                } else {
                    (&a[1], &a[0])
                };
                self.markov_key(r)?;
                gstate = Some(s.clone());
            }
        }
        let mut gstate = gstate.ok_or_else(|| Error::Type("None is not a state".into()))?;
        let key = self.markov_key(rv)?;
        let min_key = self.markov_key(minimum)?;
        let time_set = self.process_index_set(p)?;
        for k in [&key, &min_key] {
            if self.set_contains(&time_set, k)? != self.boolean(true) {
                return Err(Error::Index(
                    "The timestamps of the process are not in it's index set.".into(),
                ));
            }
        }
        let n = me::shape(&p.args()[2])?.0;
        if !matches!(n.node(), Node::Symbol(_)) {
            states = self.set_intersection(vec![states, info.states.clone()], true)?;
        }
        let union = self.set_union(
            vec![states.clone(), self.finite_set(vec![gstate.clone()], true)?],
            true,
        )?;
        let shape = me::shape(&info.matrix)?;
        for state in self.set_elements(&union)? {
            // Ge(state, n) is S.true, not Python True; the source's `is True`
            // does not add a numeric bound check here. Matrix indexing does.
            if !matches!(state.node(), Node::Number(crate::Number::Integer(_))) {
                return Err(Error::Index(format!(
                    "No information is available for ({gstate}, {state}) in transition probabilities of shape, ({}, {}). State space is zero indexed.",
                    shape.0, shape.1
                )));
            }
        }
        let gprob = if probabilities.is_empty() {
            self.one()
        } else {
            let gstates =
                self.set_union(probabilities.iter().map(|(s, _)| s.clone()).collect(), true)?;
            let gs = self.set_elements(&gstates)?;
            let value = if gs.len() == 1 {
                gstate = gs[0].clone();
                probabilities[0].1.clone()
            } else if Some(gs.len()) == self.set_elements(&info.states)?.len().checked_sub(1) {
                let missing = self.set_complement(&info.states, &gstates, true)?;
                gstate = self.set_elements(&missing)?[0].clone();
                self.sub(
                    &self.one(),
                    &self.op_sum(probabilities.iter().map(|(_, v)| v.clone())),
                )?
            } else {
                return Err(Error::InvalidArgument("Conflicting information.".into()));
            };
            let set = self.finite_set(vec![gstate.clone()], true)?;
            if let Some((_, v)) = probabilities.iter_mut().find(|(s, _)| s == &set) {
                *v = value.clone();
            } else {
                probabilities.push((set, value.clone()));
            }
            value
        };
        let states = self.set_elements(&states)?;
        if minimum == rv {
            let mut terms = vec![];
            for state in states {
                let set = self.finite_set(vec![state], true)?;
                terms.push(
                    probabilities
                        .iter()
                        .find(|(s, _)| s == &set)
                        .map(|(_, v)| v.clone())
                        .ok_or_else(|| Error::KeyExpr(set.clone()))?,
                );
            }
            return Ok(self.op_sum(terms));
        }
        let delta = self.sub(&key, &min_key)?;
        let matrix = if self.markov_is_continuous(p) {
            self.lambda_call1(transition, &delta)?
        } else {
            self.markov_power(transition, &delta)?
        };
        if !me::is_matrix(&matrix) && !states.is_empty() {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute '__getitem__'",
                crate::order::class_name(&matrix)
            )));
        }
        let terms = states
            .iter()
            .map(|s| me::matexpr::getitem(&matrix, &gstate, s))
            .collect::<Result<Vec<_>>>()?;
        self.mul([gprob, self.op_sum(terms)])
    }
}
