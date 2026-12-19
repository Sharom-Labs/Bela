//! `LRASolver.from_encoded_cnf`: the binary predicates of an encoded CNF
//! as a tableau (one slack variable per sum of terms, `A x = 0`) and a
//! bound on one variable per literal. Predicates that are always true or
//! always false become unit conflict clauses.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeSet;

use num_rational::BigRational;
use num_traits::Zero;

use super::{Boundary, LraError, LraSolver, Var};
use crate::assume::{Fact, ask as fact};
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::Number;
use crate::predicate::{Pred, as_applied_builtin, as_predicate};

/// The preprocessed problem: the solver, the unit conflict clauses, and
/// (for inspection) the nonslack terms, the slack names and the sums the
/// slack variables stand for.
pub struct Preprocessed {
    pub solver: LraSolver,
    pub conflicts: Vec<Vec<i64>>,
    pub nonslack: Vec<Expr>,
    pub slack_names: Vec<String>,
    pub slack_sums: Vec<Expr>,
}

fn unhandled<T>(m: impl Into<String>) -> Result<T, LraError> {
    Err(LraError::Unhandled(m.into()))
}

fn is_bool(e: &Expr, v: bool) -> bool {
    matches!(e.node(), Node::Special(s) if *s == if v { Special::True } else { Special::False })
}

fn rational(e: &Expr) -> Option<BigRational> {
    match e.as_number()? {
        Number::Integer(_) | Number::Rational(_) => Some(e.as_number()?.exact_value()),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LraPreprocessContext {
    /// `LRASolver.from_encoded_cnf(encoded_cnf)` for the encoding `items`
    /// (each atom with its number, in the encoding's order).
    fn lra_from_encoded(&self, items: &[(Expr, i64)]) -> Result<Preprocessed, LraError>;
}

impl LraPreprocessContext for crate::Context {
    fn lra_from_encoded(&self, items: &[(Expr, i64)]) -> Result<Preprocessed, LraError> {
        let mut conflicts = vec![];
        let mut rows: Vec<Expr> = vec![];
        let mut s_subs: Vec<(Expr, usize)> = vec![];
        // the variables: nonbasic terms, then the slack ones
        let mut nonbasic: Vec<Expr> = vec![];
        let mut basic: Vec<String> = vec![];
        let mut var_of: Vec<(Expr, usize)> = vec![]; // term -> nonbasic index
        // a slack variable is referred to as `n_nonbasic + k` at the end
        enum V {
            Term(usize),
            Slack(usize),
        }
        let mut pending: Vec<(i64, V, BigRational, bool, bool, bool)> = vec![];

        for (prop, enc) in items {
            let mut prop = prop.clone();
            if as_predicate(&prop).is_some() {
                let d = self.dummy(None, &[], None)?;
                prop = self.applied(&prop, &[d]);
            }
            let Some((p, args)) = as_applied_builtin(&prop).map(|(p, a)| (p, a.to_vec())) else {
                if is_bool(&prop, true) {
                    conflicts.push(vec![*enc]);
                    continue;
                }
                if is_bool(&prop, false) {
                    conflicts.push(vec![-enc]);
                    continue;
                }
                return Err(LraError::Other(crate::Error::InvalidArgument(format!(
                    "Unhandled Predicate: {}",
                    crate::display::to_str(&prop)
                ))));
            };
            if !matches!(p, Pred::Eq | Pred::Gt | Pred::Lt | Pred::Le | Pred::Ge) {
                return Err(LraError::Other(crate::Error::InvalidArgument(format!(
                    "Unhandled Predicate: {}",
                    crate::display::to_str(&prop)
                ))));
            }
            let (lhs, rhs) = (&args[0], &args[1]);
            let shown = crate::display::to_str(&prop);
            let nan = |e: &Expr| matches!(e.node(), Node::Special(Special::NaN));
            if nan(lhs) || nan(rhs) {
                return Err(LraError::Other(crate::Error::InvalidArgument(format!(
                    "{shown} contains nan"
                ))));
            }
            if fact(lhs, Fact::Imaginary) == Some(true) || fact(rhs, Fact::Imaginary) == Some(true)
            {
                return unhandled(format!("{shown} contains an imaginary component"));
            }
            let oo = |e: &Expr| matches!(e.node(), Node::Special(Special::Infinity));
            if oo(lhs) || oo(rhs) {
                return unhandled(format!("{shown} contains infinity"));
            }
            let kind = match p {
                Pred::Eq => Compound::Equality,
                Pred::Gt => Compound::StrictGreaterThan,
                Pred::Lt => Compound::StrictLessThan,
                Pred::Le => Compound::LessThan,
                _ => Compound::GreaterThan,
            };
            // _eval_binrel: variable-less quantities to True / False
            if !self.lra_has_free(lhs) && !self.lra_has_free(rhs) {
                match self.rel_is(kind, lhs, rhs)? {
                    Some(true) => {
                        conflicts.push(vec![*enc]);
                        continue;
                    }
                    Some(false) => {
                        conflicts.push(vec![-enc]);
                        continue;
                    }
                    None => return unhandled("None could not be simplified"),
                }
            }
            let mut expr = self.sub_(lhs, rhs);
            if matches!(p, Pred::Ge | Pred::Gt) {
                expr = self.neg_(&expr);
            }
            // expr should be less than (or equal to) 0
            let zero = self.int(0);
            let k = match p {
                Pred::Le | Pred::Ge => Compound::LessThan,
                Pred::Lt | Pred::Gt => Compound::StrictLessThan,
                _ => Compound::Equality,
            };
            match self.rel_is(k, &expr, &zero)? {
                Some(true) => {
                    conflicts.push(vec![*enc]);
                    continue;
                }
                Some(false) => {
                    conflicts.push(vec![-enc]);
                    continue;
                }
                None => {}
            }
            let (vars, cst) = self.sep_const_terms(&expr);
            let (vars, var_coeff) = self.sep_const_coeff(&vars);
            let cst = self.div_(&cst, &var_coeff);
            let terms = self.make_add_args(&vars);
            for term in &terms {
                let (term, _) = self.sep_const_coeff(term);
                if !var_of.iter().any(|(t, _)| *t == term) {
                    var_of.push((term.clone(), nonbasic.len()));
                    nonbasic.push(term);
                }
            }
            let var = if terms.len() > 1 {
                let k = match s_subs.iter().find(|(v, _)| *v == vars) {
                    Some((_, k)) => *k,
                    None => {
                        let k = basic.len();
                        basic.push(format!("_s{}", k + 1));
                        s_subs.push((vars.clone(), k));
                        rows.push(vars.clone());
                        k
                    }
                };
                V::Slack(k)
            } else {
                let i = var_of
                    .iter()
                    .find(|(t, _)| *t == terms[0])
                    .map(|(_, i)| *i)
                    .expect("the term's variable");
                V::Term(i)
            };
            let equality = p == Pred::Eq;
            // The coefficient's sign decides the bound's direction: an
            // unknown sign must not default to "lower".
            let upper = if equality {
                false
            } else {
                match self.rel_is(Compound::StrictGreaterThan, &var_coeff, &zero)? {
                    Some(b) => b,
                    None => return unhandled("a coefficient of unknown sign"),
                }
            };
            let strict = matches!(p, Pred::Gt | Pred::Lt);
            let Some(bound) = rational(&self.neg_(&cst)) else {
                return unhandled("Non-rational numbers are not handled");
            };
            pending.push((*enc, var, bound, upper, equality, strict));
        }

        // Nonlinearity: no symbol in two variables
        let mut seen = BTreeSet::new();
        for t in &nonbasic {
            for s in self.free_symbols(t) {
                if !seen.insert(s) {
                    return unhandled("Nonlinearity is not handled");
                }
            }
        }

        // linear_eq_to_matrix(A, nonbasic + basic): the rows `sum - s_k`
        let n = nonbasic.len() + basic.len();
        let mut a = vec![vec![BigRational::zero(); n]; rows.len()];
        for (r, sum) in rows.iter().enumerate() {
            for t in self.make_add_args(sum) {
                let (term, coeff) = self.sep_const_coeff(&t);
                let Some(c) = rational(&coeff) else {
                    return unhandled("Non-rational numbers are not handled");
                };
                let i = var_of
                    .iter()
                    .find(|(x, _)| *x == term)
                    .map(|(_, i)| *i)
                    .expect("a nonbasic term");
                a[r][i] += c;
            }
            a[r][nonbasic.len() + r] = BigRational::from_integer((-1).into());
        }

        let mut vars: Vec<Var> = nonbasic
            .iter()
            .map(|t| Var::new(crate::display::to_str(t)))
            .collect();
        vars.extend(basic.iter().map(|s| Var::new(s.clone())));
        let col = |v: &V| match v {
            V::Term(i) => *i,
            V::Slack(k) => nonbasic.len() + k,
        };
        let enc_to_boundary = pending
            .iter()
            .map(|(enc, v, bound, upper, equality, strict)| {
                (
                    *enc,
                    Boundary::new(col(v), bound.clone(), *upper, *equality, *strict),
                )
            })
            .collect();
        let n_nonslack = nonbasic.len();
        Ok(Preprocessed {
            solver: LraSolver::new(a, n_nonslack, vars, enc_to_boundary),
            conflicts,
            nonslack: nonbasic,
            slack_names: basic,
            slack_sums: s_subs.into_iter().map(|(v, _)| v).collect(),
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LraPreprocessContextInternal {
    fn lra_has_free(&self, e: &Expr) -> bool;
    /// `_sep_const_terms(expr)`: the terms with and without symbols.
    fn sep_const_terms(&self, e: &Expr) -> (Expr, Expr);
    /// `_sep_const_coeff(expr)`: the symbolic and constant factors (a sum
    /// is all symbolic).
    fn sep_const_coeff(&self, e: &Expr) -> (Expr, Expr);
    fn rel_is(&self, k: Compound, a: &Expr, b: &Expr) -> crate::Result<Option<bool>>;
}

impl LraPreprocessContextInternal for crate::Context {
    fn lra_has_free(&self, e: &Expr) -> bool {
        !self.free_symbols(e).is_empty()
    }
    fn sep_const_terms(&self, e: &Expr) -> (Expr, Expr) {
        let (mut var, mut cst) = (vec![], vec![]);
        for t in self.make_add_args(e) {
            if self.lra_has_free(&t) {
                var.push(t);
            } else {
                cst.push(t);
            }
        }
        (self.add_(var), self.add_(cst))
    }
    fn sep_const_coeff(&self, e: &Expr) -> (Expr, Expr) {
        if matches!(e.node(), Node::Add(_)) {
            return (e.clone(), self.int(1));
        }
        let (mut var, mut cst) = (vec![], vec![]);
        for c in self.make_mul_args(e) {
            if self.lra_has_free(&c) {
                var.push(c);
            } else {
                cst.push(c);
            }
        }
        (self.mul_(var), self.mul_(cst))
    }
    fn rel_is(&self, k: Compound, a: &Expr, b: &Expr) -> crate::Result<Option<bool>> {
        let r = self.relational(k, a, b)?;
        Ok(if is_bool(&r, true) {
            Some(true)
        } else if is_bool(&r, false) {
            Some(false)
        } else {
            None
        })
    }
}
