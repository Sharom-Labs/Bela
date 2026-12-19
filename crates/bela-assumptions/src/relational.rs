//! The binary relations `Q.eq`, `Q.ne`, `Q.gt`, `Q.ge`, `Q.lt`, `Q.le`
//! (`sympy/assumptions/relation/`) and the three-valued comparisons of
//! `sympy/core/relational.py` (`is_eq`, `is_ge`, ...) under new-style
//! assumptions.
//!
//! The comparisons first run without assumptions (as `Eq`, `Gt`, ...
//! evaluate); when that is undecided and there are assumptions, they ask
//! again with the old-style facts of both sides answered under the
//! assumptions (SymPy's `AssumptionsWrapper`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::ask::{Asker, is_true};
use crate::Result;
use crate::assume::{Fact, fuzzy_and, fuzzy_not};
use crate::build::logic::{is_boolean, is_expr};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::predicate::Pred;

/// `is_eq(lhs, rhs)` without assumptions.
pub fn is_eq(lhs: &Expr, rhs: &Expr) -> Option<bool> {
    lhs.context().is_eq(lhs, rhs)
}

/// `is_ge(lhs, rhs)` without assumptions.
pub fn is_ge(lhs: &Expr, rhs: &Expr) -> Option<bool> {
    lhs.context().is_ge(lhs, rhs)
}

fn xor(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    Some(a? != b?)
}

fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NaN))
}

impl Asker<'_> {
    fn assumptions_opt(&self) -> Option<&Expr> {
        // the default assumptions of is_eq & co. are None
        if is_true(&self.assumptions) {
            None
        } else {
            Some(&self.assumptions)
        }
    }

    /// `EqualityPredicate.eval`, ...: the comparison under the
    /// assumptions.
    pub(crate) fn eval_binrel(&self, p: Pred, args: &[Expr]) -> Result<Option<bool>> {
        self.eval_binrel_with_carrier(p, args)
            .map(|(value, _)| value)
    }

    pub(crate) fn eval_binrel_with_carrier(
        &self,
        p: Pred,
        args: &[Expr],
    ) -> Result<(Option<bool>, bool)> {
        let (l, r) = (&args[0], &args[1]);
        let a = self.assumptions_opt();
        let g = self.global;
        let c = self.ctx;
        if p == Pred::Ge {
            return c.is_ge_assuming_with_carrier(l, r, a, g);
        }
        if p == Pred::Le {
            return c.is_ge_assuming_with_carrier(r, l, a, g);
        }
        let result = match p {
            Pred::Eq => c.is_eq_assuming(l, r, a, g)?,
            Pred::Ne => fuzzy_not(c.is_eq_assuming(l, r, a, g)?),
            Pred::Gt => fuzzy_not(c.is_ge_assuming(r, l, a, g)?),
            Pred::Lt => fuzzy_not(c.is_ge_assuming(l, r, a, g)?),
            _ => None,
        };
        Ok((result, false))
    }

    /// `AppliedBinaryRelation._eval_ask(assumptions)`.
    pub(crate) fn binrel_eval_ask(
        &self,
        p: Pred,
        applied: &Expr,
        args: &[Expr],
    ) -> Result<Option<bool>> {
        let c = self.ctx;
        let conj: Vec<Expr> = c
            .conjuncts(&self.assumptions)
            .iter()
            .map(|a| c.binrel_pred(a))
            .collect();
        let rev = |q: Pred| -> Expr {
            match q.reversed() {
                Some(r) => c.q(r, &[args[1].clone(), args[0].clone()]),
                None => c.q(q, args),
            }
        };
        let reversed = rev(p);
        if conj.contains(applied) || conj.contains(&reversed) {
            return Ok(Some(true));
        }
        let neg = |e: &Expr| -> Expr {
            match crate::predicate::as_applied_builtin(e) {
                Some((q, a)) => match q.negated() {
                    Some(n) => c.q(n, a),
                    None => c.intern(Node::Compound(Compound::Not, Box::new([e.clone()]))),
                },
                None => e.clone(),
            }
        };
        let not = |e: &Expr| c.intern(Node::Compound(Compound::Not, Box::new([e.clone()])));
        let neg_rels = [neg(applied), neg(&reversed), not(applied), not(&reversed)];
        if neg_rels.iter().any(|r| conj.contains(r)) {
            return Ok(Some(false));
        }
        // evaluation by the comparisons
        if let Some(v) = self.eval_binrel(p, args)? {
            return Ok(Some(v));
        }
        // simplify the args and try again
        let mut simple = Vec::with_capacity(2);
        for a in args {
            simple.push(c.simplify(a, Default::default())?);
        }
        self.eval_binrel(p, &simple)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RelationalContext {
    /// `AssumptionsWrapper(e, assumptions).is_<fact>`: the old-style fact
    /// without assumptions, else `ask(Q.<fact>(e), assumptions)`.
    fn wrapped_fact(
        &self,
        e: &Expr,
        f: Fact,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<Option<bool>>;
    /// `is_ge(lhs, rhs, assumptions)`.
    fn is_ge_assuming(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<Option<bool>> {
        self.is_ge_assuming_with_carrier(lhs, rhs, assumptions, global)
            .map(|(value, _)| value)
    }
    /// `is_ge` with the numeric comparison's symbolic truth carrier.
    fn is_ge_assuming_with_carrier(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<(Option<bool>, bool)>;
    /// `is_eq(lhs, rhs, assumptions)`.
    fn is_eq_assuming(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<Option<bool>>;
}

impl RelationalContext for crate::Context {
    fn wrapped_fact(
        &self,
        e: &Expr,
        f: Fact,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<Option<bool>> {
        let Some(a) = assumptions else {
            return Ok(crate::assume::ask(e, f));
        };
        let Some(p) = Pred::from_name(f.name()) else {
            return Ok(crate::assume::ask(e, f));
        };
        self.ask_in(&self.q(p, std::slice::from_ref(e)), a, global, global)
    }
    fn is_ge_assuming_with_carrier(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<(Option<bool>, bool)> {
        if !(is_expr(lhs) && is_expr(rhs)) {
            return Err(crate::Error::Type(
                "Can only compare inequalities with Expr".into(),
            ));
        }
        let result = self.is_ge_with_carrier(lhs, rhs);
        if result.0.is_some() || assumptions.is_none() {
            return Ok(result);
        }
        let _memo = super::memo::Scope::enter();
        let w = |e: &Expr, f: Fact| self.wrapped_fact(e, f, assumptions, global);
        if w(lhs, Fact::ExtendedReal)? == Some(true) && w(rhs, Fact::ExtendedReal)? == Some(true) {
            if (w(lhs, Fact::Infinite)? == Some(true)
                && w(lhs, Fact::ExtendedPositive)? == Some(true))
                || (w(rhs, Fact::Infinite)? == Some(true)
                    && w(rhs, Fact::ExtendedNegative)? == Some(true))
            {
                return Ok((Some(true), false));
            }
            let diff = self.sub_(lhs, rhs);
            if !is_nan(&diff) {
                if let Some(v) = w(&diff, Fact::ExtendedNonnegative)? {
                    return Ok((Some(v), false));
                }
            }
        }
        Ok((None, false))
    }
    fn is_eq_assuming(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<Option<bool>> {
        let r = self.is_eq(lhs, rhs);
        if r.is_some() || assumptions.is_none() {
            return Ok(r);
        }
        let _memo = super::memo::Scope::enter();
        if lhs == rhs {
            return Ok(Some(true));
        }
        let atom = |e: &Expr| matches!(e.node(), Node::Special(s) if s.is_boolean());
        if atom(lhs) && atom(rhs) {
            return Ok(Some(false));
        }
        let sym = |e: &Expr| matches!(e.node(), Node::Symbol(_));
        if !(sym(lhs) || sym(rhs)) && is_boolean(lhs) != is_boolean(rhs) {
            return Ok(Some(false));
        }
        let w = |e: &Expr, f: Fact| self.wrapped_fact(e, f, assumptions, global);
        let (li, ri) = (w(lhs, Fact::Infinite)?, w(rhs, Fact::Infinite)?);
        if li == Some(true) || ri == Some(true) {
            if xor(li, ri) == Some(true) {
                return Ok(Some(false));
            }
            let (lr, rr) = (w(lhs, Fact::ExtendedReal)?, w(rhs, Fact::ExtendedReal)?);
            if xor(lr, rr) == Some(true) {
                return Ok(Some(false));
            }
            if fuzzy_and([lr, rr]) == Some(true) {
                if li == Some(true) && ri == Some(true) {
                    return Ok(xor(
                        w(lhs, Fact::ExtendedPositive)?,
                        fuzzy_not(w(rhs, Fact::ExtendedPositive)?),
                    ));
                }
                for (a, b) in [(lhs, rhs), (rhs, lhs)] {
                    if (w(a, Fact::ExtendedPositive)? == Some(true)
                        && w(b, Fact::ExtendedNonpositive)? == Some(true))
                        || (w(a, Fact::ExtendedNegative)? == Some(true)
                            && w(b, Fact::ExtendedNonnegative)? == Some(true))
                    {
                        return Ok(Some(false));
                    }
                }
                return Ok(None);
            }
            // Split real and imaginary parts and equate them.
            let i = self.special(Special::ImaginaryUnit);
            let split = |e: &Expr| -> Result<Option<(Vec<Expr>, Vec<Expr>)>> {
                let (mut re, mut im) = (vec![], vec![]);
                for t in self.make_add_args(e) {
                    if w(&t, Fact::ExtendedReal)? == Some(true) {
                        re.push(t);
                    } else if w(&self.mul_(vec![i.clone(), t.clone()]), Fact::ExtendedReal)?
                        == Some(true)
                    {
                        im.push(t);
                    } else {
                        return Ok(None);
                    }
                }
                Ok(Some((re, im)))
            };
            if let Some((lre, lim)) = split(lhs)? {
                if let Some((rre, rim)) = split(rhs)? {
                    let eq_real =
                        self.is_eq_assuming(&self.add_(lre), &self.add_(rre), assumptions, global)?;
                    let eq_imag = self.is_eq_assuming(
                        &self.mul_(vec![i.clone(), self.add_(lim)]),
                        &self.mul_(vec![i.clone(), self.add_(rim)]),
                        assumptions,
                        global,
                    )?;
                    return Ok(fuzzy_and([eq_real, eq_imag]));
                }
            }
            // Compare e.g. zoo with 1+I*oo by comparing args
            let al = self.func_(Func::Arg, vec![lhs.clone()]);
            let ar = self.func_(Func::Arg, vec![rhs.clone()]);
            if !(is_nan(&al) && is_nan(&ar)) {
                return self.is_eq_assuming(&al, &ar, assumptions, global);
            }
        }
        if is_expr(lhs) && is_expr(rhs) {
            if !(w(lhs, Fact::Finite)? == Some(true) && w(rhs, Fact::Finite)? == Some(true)) {
                for term in self.eq_cancelled_terms(lhs, rhs) {
                    if w(&term, Fact::Finite)? != Some(true) {
                        return Ok(None);
                    }
                }
            }
            // see if the difference evaluates
            let dif = self.sub_(lhs, rhs);
            match w(&dif, Fact::Zero)? {
                Some(false) if w(&dif, Fact::Commutative)? == Some(true) => {
                    return Ok(Some(false));
                }
                Some(true) => return Ok(Some(true)),
                _ => {}
            }
            // (The Float coefficient and `_n2` tests don't depend on the
            // assumptions; `is_eq` without them has done them.)
            let (n, d) = self.as_numer_denom(&dif);
            let mut rv = None;
            if w(&n, Fact::Zero)? == Some(true) {
                rv = w(&d, Fact::Nonzero)?;
            } else if w(&n, Fact::Finite)? == Some(true) {
                if w(&d, Fact::Infinite)? == Some(true) {
                    rv = Some(true);
                } else if w(&n, Fact::Zero)? == Some(false) {
                    rv = w(&d, Fact::Infinite)?;
                }
            } else {
                for a in self.make_add_args(&n) {
                    if w(&a, Fact::Infinite)? == Some(true) {
                        rv = Some(false);
                        break;
                    }
                }
            }
            if rv.is_some() {
                return Ok(rv);
            }
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RelationalContextInternal {
    /// `And.make_args(e)` (SymPy's `conjuncts`).
    fn conjuncts(&self, e: &Expr) -> Vec<Expr>;
}

impl RelationalContextInternal for crate::Context {
    fn conjuncts(&self, e: &Expr) -> Vec<Expr> {
        match e.node() {
            Node::Compound(Compound::And, a) => a.to_vec(),
            _ => vec![e.clone()],
        }
    }
}
