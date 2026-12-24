//! `sympy/assumptions/lra_satask.py`: `ask` for linear (in)equalities by
//! the SAT solver with the LRA theory solver.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::CnfContext;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_logic::prelude::*;

use super::cnf::{Cnf, Encoded};
use crate::assume::{Fact, ask as fact};
use crate::expr::{Expr, Node, Special};
use crate::predicate::{Pred, PredRef, as_applied, as_applied_builtin, as_predicate};
use bela_logic::lra::LraError;
use bela_logic::sat::dpll2::SatSolver;

type R<T> = Result<T, LraError>;

/// `WHITE_LIST`: the predicates the LRA solver always handles (with
/// `Q.ne`).
fn white_listed(p: Pred) -> bool {
    use Pred::*;
    matches!(
        p,
        Eq | Gt
            | Lt
            | Le
            | Ge
            | Ne
            | Positive
            | Negative
            | Zero
            | NonZero
            | NonPositive
            | NonNegative
            | ExtendedPositive
            | ExtendedNegative
            | ExtendedNonPositive
            | ExtendedNonZero
            | NegativeInfinite
            | PositiveInfinite
    )
}

fn unhandled<T>(m: String) -> R<T> {
    Err(LraError::Unhandled(m))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LraSataskContext {
    /// `lra_satask(proposition, assumptions, context)`.
    fn lra_satask(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
    ) -> R<Option<bool>>;
    /// `extract_pred_from_old_assum(all_exprs)`: the old-style assumptions
    /// of the expressions as predicates.
    fn pred_from_old_assum(&self, exprs: &[Expr]) -> R<Vec<Expr>>;
    /// `satisfiable(enc, use_lra_theory=True) is not False`.
    fn lra_satisfiable(&self, enc: &Encoded) -> R<bool>;
}

impl LraSataskContext for crate::Context {
    fn lra_satask(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
    ) -> R<Option<bool>> {
        let props = self.assume_cnf(proposition)?;
        let nprops = self.assume_cnf(&self.not(proposition)?)?;
        let cnf = self.assume_cnf(assumptions)?;
        let mut factbase = Encoded::from_cnf(&cnf);
        factbase.add_cnf(&self.assume_cnf_all(context)?);
        self.lra_check_satisfiability(&props, &nprops, &factbase)
    }
    fn pred_from_old_assum(&self, exprs: &[Expr]) -> R<Vec<Expr>> {
        let mut ret = vec![];
        for e in exprs {
            if self.free_symbols(e).is_empty() {
                continue;
            }
            let s = crate::display::to_str(e);
            if fact(e, Fact::Real) != Some(true) {
                return unhandled(format!("LRASolver: {s} must be real"));
            }
            // I times an imaginary variable is real
            if let Node::Mul(a) = e.node() {
                if a.iter().any(|x| fact(x, Fact::Real) != Some(true)) {
                    return unhandled(format!("LRASolver: {s} must be real"));
                }
            }
            if fact(e, Fact::Integer) == Some(true) && fact(e, Fact::Zero) != Some(true) {
                return unhandled(format!("LRASolver: {s} is an integer"));
            }
            if fact(e, Fact::Integer) == Some(false) {
                return unhandled(format!("LRASolver: {s} can't be an integer"));
            }
            if fact(e, Fact::Rational) == Some(false) {
                return unhandled(format!("LRASolver: {s} is irational"));
            }
            for (f, p) in [
                (Fact::Zero, Pred::Zero),
                (Fact::Positive, Pred::Positive),
                (Fact::Negative, Pred::Negative),
                (Fact::Nonzero, Pred::NonZero),
                (Fact::Nonpositive, Pred::NonPositive),
                (Fact::Nonnegative, Pred::NonNegative),
            ] {
                if fact(e, f) == Some(true) {
                    ret.push(self.q(p, std::slice::from_ref(e)));
                    break;
                }
            }
        }
        Ok(ret)
    }
    fn lra_satisfiable(&self, enc: &Encoded) -> R<bool> {
        let items: Vec<(Expr, i64)> = enc
            .symbols
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i as i64 + 1))
            .collect();
        // A statement that isn't a relation, as that a number is in a set.
        for symbol in &enc.symbols {
            let truth = matches!(symbol.node(), Node::Special(Special::True | Special::False));
            if !truth && as_applied(symbol).is_none() && as_predicate(symbol).is_none() {
                let shown = crate::display::to_str(symbol);
                return unhandled(format!("LRASolver: {shown} is an unhandled predicate"));
            }
        }
        let pre = self.lra_from_encoded(&items)?;
        let mut clauses = vec![];
        for c in enc.data.iter().chain(pre.conflicts.iter()) {
            let lits: Vec<i64> = c.iter().copied().filter(|&l| l != 0).collect();
            if lits.is_empty() {
                return Ok(false);
            }
            clauses.push(lits);
        }
        let mut solver = SatSolver::new(clauses, enc.symbols.len(), Some(Box::new(pre.solver)));
        Ok(solver.next_model().is_some())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LraSataskContextInternal {
    /// `check_satisfiability(prop, _prop, factbase)` of `lra_satask`.
    fn lra_check_satisfiability(
        &self,
        prop: &Cnf,
        nprop: &Cnf,
        factbase: &Encoded,
    ) -> R<Option<bool>>;
    /// `_pred_to_binrel(pred)`: the sign predicates as binary relations
    /// against 0 (`Q.positive_infinite` and `Q.negative_infinite` are
    /// `false`).
    fn pred_to_binrel(&self, pred: &Expr) -> Expr;
    /// `_preprocess(enc_cnf)`: the CNF over `Q.eq`, `Q.gt`, `Q.lt`,
    /// `Q.ge` and `Q.le` alone (an unequality is two strict
    /// inequalities).
    fn lra_preprocess(&self, enc: &Encoded) -> Encoded;
}

impl LraSataskContextInternal for crate::Context {
    fn lra_check_satisfiability(
        &self,
        prop: &Cnf,
        nprop: &Cnf,
        factbase: &Encoded,
    ) -> R<Option<bool>> {
        let mut sat_true = factbase.clone();
        let mut sat_false = factbase.clone();
        sat_true.add_cnf(prop);
        sat_false.add_cnf(nprop);

        let mut all_exprs: Vec<Expr> = vec![];
        for p in &sat_true.symbols {
            if let Some((f, args)) = as_applied(p) {
                let ok = matches!(as_predicate(f), Some(PredRef::Builtin(q)) if white_listed(q));
                if !ok {
                    return unhandled(format!(
                        "LRASolver: {} is an unhandled predicate",
                        crate::display::to_str(p)
                    ));
                }
                for a in args {
                    if !all_exprs.contains(a) {
                        all_exprs.push(a.clone());
                    }
                }
            }
        }
        // Undefined subexpressions are not ordered real LRA quantities
        // either: checking only a top-level NaN let held Abs(NaN) compare
        // as a real constant and turn an unknown norm predicate into True.
        if crate::traverse::any_post_order(&all_exprs, |e| {
            matches!(e.node(), Node::Special(Special::NaN))
        }) {
            return unhandled("LRASolver: nan".into());
        }

        // the old assumptions as predicates
        for assm in self.pred_from_old_assum(&all_exprs)? {
            for enc in [&mut sat_true, &mut sat_false] {
                let v = enc.var(&assm);
                enc.data.push(vec![v]);
            }
        }

        let sat_true = self.lra_preprocess(&sat_true);
        let sat_false = self.lra_preprocess(&sat_false);
        let can_be_true = self.lra_satisfiable(&sat_true)?;
        let can_be_false = self.lra_satisfiable(&sat_false)?;
        match (can_be_true, can_be_false) {
            (true, true) => Ok(None),
            (true, false) => Ok(Some(true)),
            (false, true) => Ok(Some(false)),
            (false, false) => Err(LraError::Other(crate::Error::InvalidArgument(
                "Inconsistent assumptions".into(),
            ))),
        }
    }
    fn pred_to_binrel(&self, pred: &Expr) -> Expr {
        use Pred::*;
        let Some((mut p, args)) = as_applied_builtin(pred) else {
            return pred.clone();
        };
        p = match p {
            ExtendedPositive => Positive,
            ExtendedNegative => Negative,
            ExtendedNonPositive => NonPositive,
            ExtendedNonZero => NonZero,
            NegativeInfinite | PositiveInfinite => return self.boolean(false),
            p => p,
        };
        let a = args[0].clone();
        let zero = self.int(0);
        let to = match p {
            Positive => Gt,
            Negative => Lt,
            Zero => Eq,
            NonPositive => Le,
            NonNegative => Ge,
            NonZero => Ne,
            _ => return self.q(p, args),
        };
        self.q(to, &[a, zero])
    }
    fn lra_preprocess(&self, enc: &Encoded) -> Encoded {
        let mut out = Encoded::default();
        for clause in &enc.data {
            let mut new = vec![];
            for &lit in clause {
                if lit == 0 {
                    new.push(0);
                    continue;
                }
                let atom = &enc.symbols[lit.unsigned_abs() as usize - 1];
                let mut negated = lit < 0;
                let sign = if negated { -1 } else { 1 };
                let mut prop = self.pred_to_binrel(atom);
                let Some((mut p, args)) = as_applied_builtin(&prop).map(|(p, a)| (p, a.to_vec()))
                else {
                    let v = out.var(&prop);
                    new.push(sign * v);
                    continue;
                };
                if negated && p == Pred::Eq {
                    negated = false;
                    p = Pred::Ne;
                    prop = self.q(Pred::Ne, &args);
                }
                if p == Pred::Ne {
                    if negated {
                        let v = out.var(&self.q(Pred::Eq, &args));
                        new.push(v);
                    } else {
                        for q in [Pred::Gt, Pred::Lt] {
                            let v = out.var(&self.q(q, &args));
                            new.push(v);
                        }
                    }
                    continue;
                }
                let v = out.var(&prop);
                new.push(v * sign);
            }
            out.data.push(new);
        }
        out
    }
}
