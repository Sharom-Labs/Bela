//! `is_ge`, `is_gt`, `is_le` and `is_lt` from `sympy/core/relational.py`:
//! three-valued comparisons that use numeric values when both sides are
//! comparable numbers, and the sign of the difference otherwise.

use super::evalf::EvalfOptions;
use super::num::Coeff;
use crate::assume::{facts, fuzzy_not, is_number};
use crate::expr::{Context, Expr, Func, Special};
use crate::number::Number;

/// Entries kept in the `is_ge` memo before it is cleared.
const IS_GE_LIMIT: usize = 4096;

type GeTruth = (Option<bool>, bool);
type IsGeMemo = std::collections::HashMap<(crate::build::memo::ContextKey, Expr, Expr), GeTruth>;

thread_local! {
    /// `is_ge(lhs, rhs)` by (context and construction profile, lhs, rhs),
    /// past the exact cases.
    static IS_GE: std::cell::RefCell<IsGeMemo> = std::cell::RefCell::new(IsGeMemo::new());
}

pub(super) fn clear_memo() {
    IS_GE.with(|m| m.borrow_mut().clear());
}

/// Exact numeric relations need neither a temporary difference nor evalf.
/// Keep floats on the existing significance/precision-sensitive path.
fn exact_number_cmp(lhs: &Expr, rhs: &Expr) -> Option<std::cmp::Ordering> {
    let (a, b) = (lhs.as_number()?, rhs.as_number()?);
    if !(a.is_exact() && b.is_exact()) {
        return None;
    }
    if lhs == rhs {
        return Some(std::cmp::Ordering::Equal);
    }
    Some(match (a, b) {
        (Number::Integer(a), Number::Integer(b)) => a.cmp(b),
        _ => a.cmp_value(b),
    })
}

/// These symbol domains contain EVERY finite real value: equality with a
/// fixed rational can be either true or false. No difference/sign analysis
/// can decide it. Inspect closed assumptions, not just the supplied hints;
/// stronger domains (integer, signed, nonzero, noncommutative, ...) fall back.
fn symbol_equality_is_undetermined(symbol: &Expr, number: &Expr) -> bool {
    use crate::assume::Fact;
    let (crate::expr::Node::Symbol(symbol), Some(number)) = (symbol.node(), number.as_number())
    else {
        return false;
    };
    number.is_exact()
        && symbol.subclass().is_none()
        && !symbol.is_wild()
        && !symbol.is_wild_function()
        && symbol.assumptions().iter().all(|&(fact, value)| {
            matches!(
                (fact, value),
                (
                    Fact::Commutative
                        | Fact::Complex
                        | Fact::ExtendedReal
                        | Fact::Finite
                        | Fact::Hermitian
                        | Fact::Real,
                    true
                ) | (Fact::Infinite | Fact::Imaginary, false)
            )
        })
}

/// Preserve concrete numeric argument errors in comparisons. Unsupported
/// native evaluation and exhausted precision still leave the order unknown.
fn comparison_evalf(e: &Expr, dps: i64) -> Option<Expr> {
    match e.context().evalf(e, dps, &EvalfOptions::default()) {
        Ok(value) => Some(value),
        Err(super::evalf::EvalfError::Value(message)) => {
            super::defer_error(crate::Error::InvalidArgument(message));
            None
        }
        Err(super::evalf::EvalfError::Type(message)) => {
            super::defer_error(crate::Error::Type(message));
            None
        }
        Err(_) => None,
    }
}

/// Whether `e` has a root or another power of a sum that has no numeric
/// value, such as `sqrt(jn(1/3, I) + 2)`. The real and imaginary parts of
/// such a power grow with every attempt to evaluate them.
fn has_power_without_value(e: &Expr) -> bool {
    use crate::expr::Node;
    let has_function = |e: &Expr| {
        let mut stack = vec![e.clone()];
        while let Some(e) = stack.pop() {
            if matches!(e.node(), Node::Func(..)) {
                return true;
            }
            stack.extend(e.node().args().iter().cloned());
        }
        false
    };
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![e.clone()];
    while let Some(e) = stack.pop() {
        if !seen.insert(e.clone()) {
            continue;
        }
        if let Node::Pow([base, _]) = e.node()
            && matches!(base.node(), Node::Add(_))
            && has_function(base)
            && comparison_evalf(base, 2).is_some_and(|value| has_function(&value))
        {
            return true;
        }
        stack.extend(e.node().args().iter().cloned());
    }
    false
}

/// `e.is_comparable`: a real number whose value can be computed with
/// significance (`Expr.is_comparable`, using `evalf(2)`).
pub fn is_comparable(e: &Expr) -> bool {
    // A user class's own `is_comparable = True/False` class attribute.
    if let Some(v) = crate::opaque::class_is_comparable(e) {
        return v;
    }
    // These classes shadow Expr.is_comparable with a literal False. Their
    // numeric evalf can succeed, but must not bypass that class attribute.
    if matches!(
        e.node(),
        crate::expr::Node::Func(Func::ExpPolar | Func::PolarLift | Func::PrincipalBranch, _)
    ) {
        return false;
    }
    if facts(e).extended_real() == Some(false) || !is_number(e) {
        return false;
    }
    // A CRootOf is a finite algebraic number. Its exact real-root
    // classification suffices: evaluating it to two digits again cannot
    // change its comparability (unlike cancellation in general expressions).
    if matches!(
        e.node(),
        crate::expr::Node::Compound(crate::expr::Compound::CRootOf, _)
    ) && facts(e).extended_real() == Some(true)
    {
        return true;
    }
    if has_power_without_value(e) {
        return false;
    }
    let c = e.context();
    // as_real_imag(), evaluating the parts that aren't already numbers
    let ev = |p: Expr| -> Option<Coeff> {
        let p = if Coeff::of(&p).is_some_and(|c| c.is_number_class()) {
            p
        } else {
            comparison_evalf(&p, 2)?
        };
        Coeff::of(&p).filter(Coeff::is_number_class)
    };
    let (Some(n), Some(i)) = (ev(c.re_(e)), ev(c.im_(e))) else {
        return false;
    };
    if !i.is_zero() {
        // A part without any digits may be zero.
        let im = || c.intern(crate::expr::Node::Func(Func::Im, Box::new([e.clone()])));
        if i.as_number().map_or(-1, Number::prec) != 1
            || crate::ext::certified_sign::algebraic_zero(&im()) != Ok(Some(true))
        {
            return false;
        }
    }
    n.as_number().map_or(-1, Number::prec) != 1
}

impl Context {
    /// Nonconstant additive terms that subtraction would cancel completely.
    /// A zero difference coefficient is not safe evidence at infinity.
    pub fn eq_cancelled_terms(&self, lhs: &Expr, rhs: &Expr) -> Vec<Expr> {
        use crate::expr::Node;
        use std::collections::HashMap;

        if !matches!(lhs.node(), Node::Add(_)) && !matches!(rhs.node(), Node::Add(_)) {
            return vec![];
        }
        let coefficients = |e: &Expr| {
            let mut terms: HashMap<Expr, Expr> = HashMap::new();
            for term in self.make_add_args(e) {
                let (coefficient, rest) = self.as_coeff_mul(&term);
                let coefficient = coefficient.expr(self);
                terms
                    .entry(rest)
                    .and_modify(|old| *old = self.add_(vec![old.clone(), coefficient.clone()]))
                    .or_insert(coefficient);
            }
            terms
        };
        let right = coefficients(rhs);
        coefficients(lhs)
            .into_iter()
            .filter_map(|(term, coefficient)| {
                (term != self.one() && right.get(&term) == Some(&coefficient)).then_some(term)
            })
            .collect()
    }

    /// The order of `lhs` and `rhs` for the Python operators `<`, `<=`,
    /// `>` and `>=` on a number, decided without building a relational:
    /// `Float._Frel` and `Rational._Rrel` (via the Float's reflected
    /// operator) compare a Float with a Rational or a Float exactly, and a
    /// Float with another comparable number at the Float's precision.
    /// `None` leaves the comparison to the relational (`Expr.__lt__`).
    pub fn number_order(&self, lhs: &Expr, rhs: &Expr) -> Option<std::cmp::Ordering> {
        let a = lhs.as_number()?;
        if let Some(b) = rhs.as_number() {
            // `Integer.__lt__` and `Rational._Rrel` for exact numbers,
            // `_Frel` (exact for a Rational or Float operand) otherwise
            return Some(a.cmp_value(b));
        }
        let Number::Float(f) = a else { return None };
        if matches!(
            rhs.node(),
            crate::expr::Node::Special(Special::Infinity | Special::NegativeInfinity)
        ) || !is_comparable(rhs)
        {
            return None;
        }
        // other.evalf(prec_to_dps(self._prec)), compared at self._prec
        let dps = super::evalf::prec_to_dps(f.prec());
        let v = comparison_evalf(rhs, dps)?;
        if crate::ext::certified_sign::untrusted_evaluation(rhs, &v) {
            // A rounded 0 or oo decides nothing.
            return None;
        }
        let n = v.as_number().filter(|n| n.prec() > 1)?;
        let m = n.to_mpf(f.prec());
        Some(bela_mp::mpf::mpf_cmp(f.mpf(), &m).cmp(&0))
    }

    /// `_n2(a, b)`: `(a - b).evalf(2)` when both are comparable and so is
    /// the result.
    fn n2(&self, a: &Expr, b: &Expr) -> Option<Coeff> {
        if !(is_comparable(a) && is_comparable(b)) {
            return None;
        }
        let exact = self.sub_(a, b);
        let dif = comparison_evalf(&exact, 2)?;
        if !is_comparable(&dif) {
            return None;
        }
        if crate::ext::certified_sign::untrusted_evaluation(&exact, &dif) {
            // A rounded 0 or oo (an argument rounded onto a branch point)
            // decides nothing. The callers use only the sign and zero-ness
            // of the difference, so a certified sign stands in as +-1.
            return match crate::ext::certified_sign::certified_ordering(&exact)? {
                std::cmp::Ordering::Greater => Some(Coeff::int(1)),
                std::cmp::Ordering::Less => Some(Coeff::int(-1)),
                std::cmp::Ordering::Equal => None,
            };
        }
        Coeff::of(&dif)
    }

    /// `is_ge(lhs, rhs)`.
    pub fn is_ge(&self, lhs: &Expr, rhs: &Expr) -> Option<bool> {
        self.is_ge_with_carrier(lhs, rhs).0
    }

    /// Compare as `is_ge`, preserving whether the finite numeric branch
    /// returned a symbolic boolean rather than a fuzzy host truth value.
    pub fn is_ge_with_carrier(&self, lhs: &Expr, rhs: &Expr) -> (Option<bool>, bool) {
        if let Some(order) = exact_number_cmp(lhs, rhs) {
            return (Some(order != std::cmp::Ordering::Less), true);
        }
        if let Some(v) = crate::indexed::is_ge(lhs, rhs) {
            return (Some(v), false);
        }
        // `_eval_is_ge`, dispatched on the classes: AccumulationBounds
        if crate::calculus::accumbounds::is_accum(lhs)
            || crate::calculus::accumbounds::is_accum(rhs)
        {
            match self.accum_is_ge(lhs, rhs) {
                Ok(Some(v)) => return (Some(v), false),
                Ok(None) => {}
                Err(e) => {
                    super::defer_error(e);
                    return (None, false);
                }
            }
        }
        // SymPy's `lhs - rhs` is a cached Add whose assumptions persist;
        // the handlers ask the same comparison of freshly built operands
        // again and again (cosh's positivity of `Mod(im, 2*pi)`, ...).
        let key = (
            crate::build::memo::ContextKey::of(self),
            lhs.clone(),
            rhs.clone(),
        );
        if let Some(hit) = IS_GE.with(|m| m.borrow().get(&key).copied()) {
            return hit;
        }
        let Some(stamp) = super::func::eval_stamp() else {
            return self.is_ge_by_difference(lhs, rhs);
        };
        let r = self.is_ge_by_difference(lhs, rhs);
        #[cfg(test)]
        let r = super::memo::profile::test_rule("is_ge", r, || (None, false));
        if super::func::eval_stamp() == Some(stamp) {
            IS_GE.with(|m| {
                let mut m = m.borrow_mut();
                if m.len() >= IS_GE_LIMIT {
                    m.clear();
                }
                m.insert(key, r);
            });
        }
        r
    }

    /// `is_ge` past the exact and `_eval_is_ge` cases: numerically, or by
    /// the sign of the difference.
    fn is_ge_by_difference(&self, lhs: &Expr, rhs: &Expr) -> GeTruth {
        if let Some(d) = self.n2(lhs, rhs) {
            return match d {
                Coeff::Inf => (Some(true), false),
                Coeff::NegInf => (Some(false), false),
                Coeff::Num(n) => (Some(!n.is_negative()), true),
                Coeff::NaN | Coeff::Zoo | Coeff::Foreign(_) => (None, false),
            };
        }
        let (fl, fr) = (facts(lhs), facts(rhs));
        if fl.extended_real() == Some(true) && fr.extended_real() == Some(true) {
            if (fl.infinite() == Some(true) && fl.extended_positive() == Some(true))
                || (fr.infinite() == Some(true) && fr.extended_negative() == Some(true))
            {
                return (Some(true), false);
            }
            // The other two endpoint cases ask for equality with the
            // endpoint. Subtraction is not order-preserving there: the
            // difference may be indeterminate at an allowed specialization. A
            // symbol without an assumption stands for a finite number.
            if fr.infinite() == Some(true)
                && fr.extended_positive() == Some(true)
                && lhs.has_extended_symbol()
            {
                return (
                    crate::assume::fuzzy_and([fl.infinite(), fl.extended_positive()]),
                    false,
                );
            }
            if fl.infinite() == Some(true)
                && fl.extended_negative() == Some(true)
                && rhs.has_extended_symbol()
            {
                return (
                    crate::assume::fuzzy_and([fr.infinite(), fr.extended_negative()]),
                    false,
                );
            }
            let diff = self.sub_(lhs, rhs);
            if !matches!(diff.node(), crate::expr::Node::Special(Special::NaN)) {
                return (facts(&diff).extended_nonnegative(), false);
            }
        }
        (None, false)
    }

    /// `is_eq(lhs, rhs)` from `sympy/core/relational.py`. The infinite case
    /// is ported up to the comparison of real and imaginary parts, and the
    /// ratio test without `clear_coefficients`.
    pub fn is_eq(&self, lhs: &Expr, rhs: &Expr) -> Option<bool> {
        if let Some(order) = exact_number_cmp(lhs, rhs) {
            return Some(order == std::cmp::Ordering::Equal);
        }
        if symbol_equality_is_undetermined(lhs, rhs) || symbol_equality_is_undetermined(rhs, lhs) {
            return None;
        }
        crate::recursion::nested_or(|| None, || self.is_eq_guarded(lhs, rhs))
    }

    fn is_eq_guarded(&self, lhs: &Expr, rhs: &Expr) -> Option<bool> {
        use super::logic::{is_boolean, is_expr};
        use crate::assume::fuzzy_and;
        use crate::expr::{Compound, Node};
        // _eval_is_eq dispatch: (NaN, Expr) and the Tuple rules
        let nan = |e: &Expr| matches!(e.node(), Node::Special(Special::NaN));
        if (nan(lhs) && is_expr(rhs)) || (nan(rhs) && is_expr(lhs)) {
            return Some(false);
        }
        // The (floor, Expr), (ceiling, Basic) and (frac, Basic) rules.
        if let Some(r) = self.round_is_eq(lhs, rhs) {
            if r.is_some() {
                return r;
            }
        }
        if let Some(r) = self.round_is_eq(rhs, lhs) {
            if r.is_some() {
                return r;
            }
        }
        if let Some(r) = crate::ext::operations::is_eq(lhs, rhs) {
            return Some(r);
        }
        if (crate::ext::polys::is_rootof(lhs) || crate::ext::polys::is_rootof(rhs))
            && let Some(Some(r)) = crate::ext::polys::polys().crootof_is_eq(self, lhs, rhs)
        {
            return Some(r);
        }
        let tuple = |e: &Expr| matches!(e.node(), Node::Compound(Compound::Tuple, _));
        for (a, b) in [(lhs, rhs), (rhs, lhs)] {
            if tuple(a) {
                if tuple(b) {
                    if a.args().len() != b.args().len() {
                        return Some(false);
                    }
                    let r = fuzzy_and(a.args().iter().zip(b.args()).map(|(s, o)| self.is_eq(s, o)));
                    if r.is_some() {
                        return r;
                    }
                } else if is_expr(b) && !matches!(b.node(), Node::Symbol(_) | Node::Apply(..)) {
                    return Some(false);
                }
            }
        }
        if lhs == rhs {
            return Some(true);
        }
        let atom = |e: &Expr| matches!(e.node(), Node::Special(s) if s.is_boolean());
        if atom(lhs) && atom(rhs) {
            return Some(false);
        }
        let sym = |e: &Expr| matches!(e.node(), Node::Symbol(_));
        if !(sym(lhs) || sym(rhs)) && is_boolean(lhs) != is_boolean(rhs) {
            return Some(false);
        }
        if !(is_expr(lhs) && is_expr(rhs)) {
            return None;
        }
        let (fl, fr) = (facts(lhs), facts(rhs));
        let xor = |a: Option<bool>, b: Option<bool>| Some(a? != b?);
        if fl.infinite() == Some(true) || fr.infinite() == Some(true) {
            if xor(fl.infinite(), fr.infinite()) == Some(true) {
                return Some(false);
            }
            if xor(fl.extended_real(), fr.extended_real()) == Some(true) {
                return Some(false);
            }
            if fuzzy_and([fl.extended_real(), fr.extended_real()]) == Some(true) {
                if fl.infinite() == Some(true) && fr.infinite() == Some(true) {
                    return xor(fl.extended_positive(), fuzzy_not(fr.extended_positive()));
                }
                if [(fl, fr), (fr, fl)].into_iter().any(|(a, b)| {
                    (a.extended_positive() == Some(true) && b.extended_nonpositive() == Some(true))
                        || (a.extended_negative() == Some(true)
                            && b.extended_nonnegative() == Some(true))
                }) {
                    return Some(false);
                }
                return None;
            }
            // Arg(zoo) is NaN, but an unresolved argument of the other side
            // does not show that the other side cannot specialize to zoo.
            let zoo = |e: &Expr| matches!(e.node(), Node::Special(Special::ComplexInfinity));
            for (a, b) in [(lhs, &fr), (rhs, &fl)] {
                if zoo(a) {
                    if b.finite() == Some(true) {
                        return Some(false);
                    }
                    b.infinite()?;
                }
            }
            // Arg(zoo) is undefined. Comparing that NaN against an
            // unevaluated Arg cannot rule out the other side becoming zoo.
            if (matches!(lhs.node(), Node::Special(Special::ComplexInfinity))
                && fr.infinite().is_none())
                || (matches!(rhs.node(), Node::Special(Special::ComplexInfinity))
                    && fl.infinite().is_none())
            {
                return None;
            }
            // Try to split real/imaginary parts and equate them
            let i = self.imaginary_unit();
            let split = |e: &Expr| -> Option<(Vec<Expr>, Vec<Expr>)> {
                let (mut real, mut imag) = (vec![], vec![]);
                for t in self.make_add_args(e) {
                    if facts(&t).extended_real() == Some(true) {
                        real.push(t);
                    } else if facts(&self.mul_(vec![i.clone(), t.clone()])).extended_real()
                        == Some(true)
                    {
                        imag.push(t);
                    } else {
                        return None;
                    }
                }
                Some((real, imag))
            };
            if let (Some((lr, li)), Some((rr, ri))) = (split(lhs), split(rhs)) {
                if li.is_empty() && ri.is_empty() {
                    // The real parts are the question itself.
                    return None;
                }
                let eq_real = self.is_eq(&self.add_(lr), &self.add_(rr));
                let eq_imag = self.is_eq(
                    &self.mul_(vec![i.clone(), self.add_(li)]),
                    &self.mul_(vec![i, self.add_(ri)]),
                );
                return fuzzy_and([eq_real, eq_imag]);
            }
            // Compare e.g. zoo with 1+I*oo by comparing args
            let (al, ar) = (
                self.func_(Func::Arg, vec![lhs.clone()]),
                self.func_(Func::Arg, vec![rhs.clone()]),
            );
            if !(nan(&al) && nan(&ar)) {
                return self.is_eq(&al, &ar);
            }
        }
        if !(fl.finite() == Some(true) && fr.finite() == Some(true))
            && self
                .eq_cancelled_terms(lhs, rhs)
                .iter()
                .any(|term| facts(term).finite() != Some(true))
        {
            return None;
        }
        let dif = self.sub_(lhs, rhs);
        match facts(&dif).zero() {
            // (issue 10728: a noncommutative difference is never known
            // to be nonzero)
            Some(false) if crate::assume::commutes(&dif) => return Some(false),
            Some(false) => {}
            Some(true) => return Some(true),
            None => {}
        }
        // is_zero cannot help decide integer/rational with Float
        let (c, t) = self.as_coeff_add(&dif);
        if let Coeff::Num(Number::Float(f)) = &c {
            if f.is_integer_valued() {
                if facts(&t).integer() == Some(false) {
                    return Some(false);
                }
            } else if facts(&t).rational() == Some(false) {
                return Some(false);
            }
        }
        // A held expression containing an explicit nonfinite input can have
        // no numeric value. Its equality can stay unresolved; evaluating it
        // here can raise a backend domain error just to construct Eq.
        if is_number(lhs)
            && is_number(rhs)
            && !super::expr_series_support::has_illegal(lhs)
            && !super::expr_series_support::has_illegal(rhs)
            && let Some(d) = self.n2(lhs, rhs)
        {
            return Some(d.is_zero() && d.is_rational());
        }
        let (n, d) = self.as_numer_denom(&dif);
        let (fn_, fd) = (facts(&n), facts(&d));
        if fn_.zero() == Some(true) {
            return fd.nonzero();
        }
        if fn_.finite() == Some(true) {
            if fd.infinite() == Some(true) {
                return Some(true);
            }
            if fn_.zero() == Some(false) {
                let rv = fd.infinite();
                if rv.is_some() {
                    return rv;
                }
                // if the condition that makes the denominator infinite
                // does not make the original expression True then False
                // can be returned
                let Ok((l, r)) = self.clear_coefficients(&d, &self.special(Special::Infinity))
                else {
                    return None;
                };
                let subs = |e: &Expr| self.subs_(e, &l, &r).unwrap_or_else(|_| e.clone());
                let (a, b) = (subs(lhs), subs(rhs));
                if (&a, &b) != (lhs, rhs) {
                    let rv = self.is_eq(&a, &b);
                    if rv != Some(true) {
                        return rv;
                    }
                }
                return None;
            }
        } else if self
            .make_add_args(&n)
            .iter()
            .any(|a| facts(a).infinite() == Some(true))
        {
            // (inf or nan)/x != 0
            return Some(false);
        }
        None
    }

    /// `is_le(lhs, rhs)`.
    pub fn is_le(&self, lhs: &Expr, rhs: &Expr) -> Option<bool> {
        self.is_ge(rhs, lhs)
    }

    /// `is_gt(lhs, rhs)`.
    pub fn is_gt(&self, lhs: &Expr, rhs: &Expr) -> Option<bool> {
        fuzzy_not(self.is_le(lhs, rhs))
    }

    /// `is_lt(lhs, rhs)`.
    pub fn is_lt(&self, lhs: &Expr, rhs: &Expr) -> Option<bool> {
        fuzzy_not(self.is_ge(lhs, rhs))
    }
}

impl Context {
    /// `p % q`, which is `Mod(p, q)`, for the rules that compute a
    /// remainder (`None` for a zero `q`, where SymPy raises).
    pub fn mod_eval(&self, p: &Expr, q: &Expr) -> Option<Expr> {
        if facts(q).zero() == Some(true) {
            return None;
        }
        Some(self.mod_(p, q))
    }
}

/// `p % q` for numbers, as `Number.__mod__` computes it. `None` for a zero `q`,
/// and for a Float whose exact value is too large to store.
pub(crate) fn number_mod(
    c: &Context,
    a: &crate::number::Number,
    b: &crate::number::Number,
) -> Option<Expr> {
    use crate::number::Number;
    if b.is_zero() {
        return None;
    }
    match (a.as_fraction(), b.as_fraction()) {
        (Some((ap, aq)), Some((bp, bq))) => {
            // a - b*floor(a/b), exactly
            let n = ap.mul(&bq);
            let d = aq.mul(&bp);
            let (fl, _) = n.div_mod_floor(&d);
            let ra = Number::rational(ap, aq).unwrap();
            let rb = Number::rational(bp, bq).unwrap();
            let r = ra
                .add(&rb.mul(&Number::Integer(fl)).unwrap().neg())
                .unwrap();
            Some(c.number(r))
        }
        _ => {
            // Float.__mod__ and Rational.__mod__.
            let exact = |n: &Number| n.exact_value().map(Number::from_big_rational);
            let float =
                |r: Expr, prec| Some(c.number(Number::Float(r.as_number()?.to_float(prec))));
            match (a, b) {
                (Number::Float(f), Number::Rational(_)) => {
                    float(number_mod(c, &exact(a)?, b)?, f.prec())
                }
                (Number::Float(f), _) => {
                    if let Number::Float(g) = b {
                        let r = a.float_div(b)?;
                        let int_valued = match &r {
                            Number::Integer(_) => true,
                            Number::Float(q) => q.is_integer_valued(),
                            Number::Rational(_) => false,
                        };
                        if int_valued {
                            let prec = f.prec().max(g.prec());
                            return Some(c.number(Number::Float(Number::zero().to_float(prec))));
                        }
                    }
                    let (rhs, prec) = b.as_mpf_op(f.prec());
                    let m = bela_mp::mpf::mpf_mod(f.mpf(), &rhs, prec, crate::number::RND).ok()?;
                    Some(c.number(crate::number::float_new(m, prec)?))
                }
                (_, Number::Float(g)) => float(number_mod(c, a, &exact(b)?)?, g.prec()),
                _ => unreachable!("exact operands"),
            }
        }
    }
}

#[cfg(test)]
#[path = "compare/comparison_domain_tests.rs"]
mod comparison_domain_tests;
