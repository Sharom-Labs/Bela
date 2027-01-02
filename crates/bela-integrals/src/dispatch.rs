//! `Integral._eval_integral(f, x, ...)`: the antiderivative of `f`, or
//! `None` when no method finds one. The methods are tried in SymPy's order:
//!
//! 1. `risch=True`: only the Risch algorithm; `manual=True`: manual
//!    integration first;
//! 2. a `Piecewise`, piece by piece; `f` free of `x`; a polynomial in `x`;
//! 3. the Risch algorithm on all of `f`;
//! 4. term by term, after taking out the factor free of `x`: constants,
//!    `O` terms, powers of a linear function of `x`, rational functions
//!    (`ratint`), `trigintegrate`, `deltaintegrate`,
//!    `singularityintegrate`, the Risch algorithm, `heurisch`,
//!    `meijerint_indefinite`, `manualintegrate`.
//!
//! The methods are hooks (see [`super::methods`]): where an unported one
//! (`meijerint`) would be reached, the integral stays unevaluated. The
//! `NonElementaryIntegral` parts the Risch algorithm leaves are done again
//! with `risch=False`, and the integrals in a `manualintegrate` result by
//! the other methods, as SymPy does.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::CoefficientDomainContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};

use super::integral::{Conds, EvalKw, IntegralHints};
use super::methods::{Attempt, has_given_up};
use super::{has, is_integral};

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

fn is_order(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Order, _))
}

thread_local! {
    /// How often an unported method stopped an integration.
    static UNPORTED_HITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn unported_hits() -> u64 {
    UNPORTED_HITS.get()
}

/// A speculative subproblem must not mark the original integrand unported.
pub(super) fn preserve_unported_hits<T>(attempt: impl FnOnce() -> T) -> T {
    let before = unported_hits();
    let result = attempt();
    UNPORTED_HITS.set(before);
    result
}

/// `None`, for an integration stopped at an unported method.
fn unported_none() -> Result<Option<Expr>> {
    UNPORTED_HITS.set(UNPORTED_HITS.get() + 1);
    Ok(None)
}

/// Whether a method gave up the way bela stops at an unported method.
fn unported(e: &Error) -> bool {
    !crate::recursion::is_recursion_error(e)
        && matches!(e, Error::NotImplemented(_) | Error::Unsupported(_))
}

/// `result` with its integrals for a single value of a parameter, the last piece
/// after `Ne(p, v)`, at that value: `sqrt(a*(x + 1))` is 0 for `a = 0`.
fn at_the_left_out_value(c: &crate::Context, result: &Expr) -> Result<Expr> {
    let mut single = crate::hash::ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(result)) {
        if !is_piecewise(&n) {
            continue;
        }
        let [first, last] = n.args() else {
            continue;
        };
        let (Node::Compound(Compound::Unequality, sides), Node::Special(Special::True)) =
            (first.args()[1].node(), last.args()[1].node())
        else {
            continue;
        };
        let difference = c.sub_(&sides[0], &sides[1]);
        let mut found = None;
        for p in c.free_symbols_sorted(&difference) {
            if let Some(line) = c.linear_coeffs(&difference, std::slice::from_ref(&p))
                && crate::assume::is_number(&line[0])
                && !line[0].is_zero()
            {
                found = Some((c.neg_(&c.div_(&line[1], &line[0])), p));
                break;
            }
        }
        let Some((value, p)) = found else {
            continue;
        };
        let rest = &last.args()[0];
        let mut integrals = crate::hash::ExprMap::default();
        for integral in crate::traverse::post_order(std::slice::from_ref(rest)) {
            // The parameter of the condition isn't a variable of integration.
            if is_integral(&integral) && c.free_symbols(&integral.args()[0]).contains(&p) {
                let there = c.subs_(&integral, &p, &value)?;
                if !crate::undefined(&there) {
                    integrals.insert(integral, there);
                }
            }
        }
        if !integrals.is_empty() {
            let pairs = vec![
                (first.args()[0].clone(), first.args()[1].clone()),
                (c.xreplace_one(rest, &integrals), last.args()[1].clone()),
            ];
            single.insert(n.clone(), c.piecewise(pairs, true));
        }
    }
    if single.is_empty() {
        return Ok(result.clone());
    }
    Ok(c.xreplace_one(result, &single))
}

thread_local! {
    /// Whether an answer with an integral left in it is of no use.
    pub(crate) static WHOLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `f`, whose caller has no use for an answer with an integral left in it.
fn whole<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            WHOLE.set(self.0);
        }
    }
    let _restore = Restore(WHOLE.replace(true));
    f()
}

pub(super) fn is_whole() -> bool {
    WHOLE.get()
}

/// `parts`, all of which must have an antiderivative, in the order to try them:
/// the largest is the one most likely to have none, and then the others, which can
/// take long to work out, aren't needed.
fn largest_first(mut parts: Vec<Expr>) -> Vec<Expr> {
    parts.sort_by_cached_key(|e| std::cmp::Reverse(crate::rule_based::choose::size(e)));
    parts
}

/// The values of `parts` by `value`, or `None` once one of them keeps an integral.
pub(super) fn all_or_none(
    parts: Vec<Expr>,
    mut value: impl FnMut(&Expr) -> Result<Expr>,
) -> Result<Option<crate::hash::ExprMap<Expr>>> {
    let mut found = crate::hash::ExprMap::default();
    for part in largest_first(parts) {
        if found.contains_key(&part) {
            continue;
        }
        let v = value(&part)?;
        if super::has_integral(&v) {
            return Ok(None);
        }
        found.insert(part, v);
    }
    Ok(Some(found))
}

/// The integrals in `e` that are in no other one.
fn outermost_integrals(e: &Expr) -> Vec<Expr> {
    let (mut found, mut stack) = (vec![], vec![e.clone()]);
    let mut seen = crate::hash::ExprSet::default();
    while let Some(e) = stack.pop() {
        if !seen.insert(e.clone()) {
            continue;
        }
        if is_integral(&e) {
            found.push(e);
        } else {
            stack.extend(crate::order::sympy_args(&e));
        }
    }
    found
}

/// Whether `e` is infinite or undefined, or has a part that is.
fn infinite_part(e: &Expr) -> bool {
    crate::assume::facts(e).finite() == Some(false)
        || super::has_node(e, |n| {
            matches!(n.node(), Node::Special(crate::expr::Special::NaN))
                || crate::assume::facts(n).infinite() == Some(true)
        })
}

/// Whether `e` has a factor `0**p`.
fn vanishing_power(e: &Expr) -> bool {
    let zero_power = |n: &Expr| matches!(n.node(), Node::Pow([b, _]) if b.is_zero());
    zero_power(e) || matches!(e.node(), Node::Mul(_)) && e.args().iter().any(zero_power)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DispatchContextInternal {
    /// `integrate(f, x, **kwargs)` with the method flags of `kw`.
    fn integrate_kw(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Expr>;
    /// `Integral._eval_integral(f, x, meijerg, risch, manual, heurisch,
    /// conds)`.
    fn eval_integral(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>>;
    /// The Risch algorithm as one method of several: where it can't handle what
    /// it built, the next one follows. With `risch=True` that is an error.
    fn risch_or_failed(&self, f: &Expr, x: &Expr, conds: Conds) -> Result<Attempt<(Expr, Expr)>>;
    /// `i.doit(risch=False)` for a `NonElementaryIntegral` `i`: `None` when
    /// an unported method was reached, where SymPy might have evaluated
    /// more.
    fn doit_without_risch(&self, i: &Expr) -> Result<Option<Expr>>;
    /// `result.func(*[arg.doit(**eval_kwargs, final=False) if
    /// arg.has(Integral) else arg for arg in result.args]).expand(
    /// multinomial=False, log=False, power_exp=False, power_base=False)`;
    /// `None` when an unported method was reached. Where an integral has no
    /// answer, `result` itself: nothing else in it is then evaluated.
    fn doit_integral_args(&self, result: &Expr, kw: &EvalKw) -> Result<Option<Expr>>;
    /// `e` with the values `done` of its integrals, everything around them
    /// rebuilt.
    fn with_integrals_done(&self, e: &Expr, done: &crate::hash::ExprMap<Expr>) -> Result<Expr>;
    /// The Wild match used by Integral's elementary power rule. In
    /// particular, this is not structural linear-coefficient extraction.
    fn integral_power_match_coefficient(&self, base: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `Heaviside(a*x + b)*f(x)`, with `a` and `b` real: `(F(x) -
    /// F(-b/a))*Heaviside(a*x + b)` for an antiderivative `F` of `f`. It is
    /// constant where the step is 0 and continuous at the step.
    fn step_integrate(&self, g: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>>;
    /// `Piecewise.piecewise_integrate(x, **kwargs)`: each piece integrated.
    fn piecewise_integrate(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Expr>;
}

impl DispatchContextInternal for crate::Context {
    fn integrate_kw(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Expr> {
        let i = self.integral_indef(f, x)?;
        if is_integral(&i) {
            // The methods call this for a part of their own integral.
            crate::rule_based::suspended(|| self.integral_doit(&i, &kw.hints()))
        } else {
            Ok(i)
        }
    }
    fn eval_integral(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>> {
        if kw.risch == Some(true) {
            return Ok(match self.risch_integrate_hook(f, x, kw.conds)? {
                Attempt::Done((r, i)) => {
                    let i = super::risch::claims::confirmed(self, f, x, i)?;
                    Some(self.add_(vec![r, i]))
                }
                // Without an integral there may still be a proof of that.
                _ if super::risch::proof::not_elementary(self, f, x).is_ok() => {
                    let i = super::risch::nonelementary::non_elementary_integral(self, f, x)?;
                    is_integral(&i).then_some(i)
                }
                _ => None,
            });
        }
        if kw.manual == Some(true) {
            match self.manualintegrate_hook(f, x)? {
                Attempt::Done(r) if !is_integral(&r) => return Ok(Some(r)),
                Attempt::Unported => return unported_none(),
                _ => {}
            }
        }
        if is_piecewise(f) {
            return self.piecewise_integrate(f, x, kw).map(Some);
        }
        if !has(f, x) {
            return self.py_mul(f, x).map(Some);
        }
        if !crate::build::logic::is_expr(f) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'as_poly'",
                crate::order::class_name(f)
            )));
        }
        if !kw.special() {
            if kw.manual != Some(false)
                && let Some(primitive) = super::normal_forms::atan_quadratic_radical(self, f, x)?
            {
                return Ok(Some(primitive));
            }
            // `poly.integrate().as_expr()` only collects terms, so a power
            // kept whole in the coefficients' domain (`exp(2**64 + 1)`, a
            // Python int exponent of `E` in SymPy) gives SymPy's answer.
            let fast = bela_polytools::poly::with_kept_powers(
                bela_polytools::poly::KeptPowers::Any,
                || -> Result<Option<Expr>> {
                    let Some(p) = self.as_poly_opt(f, std::slice::from_ref(x))? else {
                        return Ok(None);
                    };
                    // EX storage of an infinite numerical complex part is
                    // not a certificate for a polynomial antiderivative.
                    self.require_finite_complex_ground(&p)?;
                    let p = self.poly_integrate(&p, 0, 1)?;
                    Ok(Some(self.poly_as_expr(&p)))
                },
            )?;
            if fast.is_some() {
                return Ok(fast);
            }
        }
        if matches!(f.node(), Node::Add(_))
            && !kw.special()
            && crate::traverse::post_order(std::slice::from_ref(f))
                .iter()
                .any(|a| matches!(a.node(), Node::Compound(Compound::AccumBounds, _)))
            && !bela_polytools::coefficient_domain::needs_coefficient_validation(f)
        {
            // Interval coefficients are already accepted constants, but not
            // elements of a coefficient field. Split off an independent
            // summand by linearity before asking Risch to divide polynomials.
            // Scalar/opaque coefficients keep their existing normalization;
            // nonfinite inputs keep their original validation path.
            let (constant, dependent) = self.as_independent(f, std::slice::from_ref(x), Some(true));
            if !constant.is_zero()
                && let Some(primitive) = self.eval_integral(&dependent, x, kw)?
            {
                return Ok(Some(self.add2_(&self.py_mul(&constant, x)?, &primitive)));
            }
        }
        if !kw.special() && kw.heurisch != Some(true) && kw.manual != Some(false) {
            match super::exponential_trig_rational::integrate(self, f, x) {
                Ok(Some(r)) => return Ok(Some(r)),
                Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
                _ => (),
            }
            if kw.risch != Some(true)
                && let Some(r) = super::long_exponential_polynomial::integrate(self, f, x, kw)?
            {
                return Ok(Some(r));
            }
        }
        if kw.risch != Some(false) {
            match self.risch_or_failed(f, x, kw.conds)? {
                Attempt::Done((result, i)) => {
                    if i.is_zero() {
                        return Ok(Some(result));
                    }
                    // There was a nonelementary integral. Try integrating
                    // it; if no part of it is integrated by the Risch
                    // algorithm, use the original function.
                    return Ok(if result.is_zero() {
                        let nei = super::risch::nonelementary::non_elementary_integral(self, f, x)?;
                        self.doit_without_risch(&nei)?
                    } else {
                        self.doit_without_risch(&i)?
                            .map(|r| self.add_(vec![result, r]))
                    });
                }
                Attempt::Unported => return unported_none(),
                Attempt::Failed => {
                    // bela: the integrand's normal forms (normal_forms.rs).
                    use super::normal_forms::NormalFormContextInternal as _;
                    if let Some(r) = self.integrate_normal_forms(f, x, kw)? {
                        return Ok(Some(r));
                    }
                }
            }
        }
        let args = match f.node() {
            Node::Add(_) => largest_first(crate::order::sympy_args(f)),
            _ => vec![f.clone()],
        };
        // `manual` remains the original parameter; only the recursive
        // eval_kwargs dictionary changes after a partial manual result.
        let manual = kw.manual;
        let mut kw = *kw;
        let mut parts = vec![];
        let meijerg = kw.meijerg == Some(true);
        for g in &args {
            let (coeff, g) = self.as_independent(g, std::slice::from_ref(x), None);
            if g.is_one() && !meijerg {
                parts.push(self.py_mul(&coeff, x)?);
                continue;
            }
            if is_order(&g) {
                let h = self.eval_integral(&self.remove_o(&g), x, &kw)?;
                if let Some(h) = h {
                    let o_expr = &g.args()[0];
                    if let Some(he) = self.eval_integral(o_expr, x, &kw)? {
                        let vars: Vec<(Expr, Expr)> = g.args()[1..]
                            .iter()
                            .map(|t| (t.args()[0].clone(), self.zero()))
                            .collect();
                        let ho = self.order(&he, Some(&vars))?;
                        parts.push(self.py_mul(&coeff, &self.add_(vec![h, ho]))?);
                        continue;
                    }
                }
                return Ok(None);
            }
            if let Node::Pow([base, e]) = g.node()
                && !has(e, x)
                && !meijerg
                && let Some(a) = self.integral_power_match_coefficient(base, x)?
            {
                let h = if *e == self.int(-1) {
                    self.func_(Func::Log, vec![base.clone()])
                } else {
                    let e1 = self.add2_(e, &self.one());
                    let h2 = self.div_(&self.pow_(base, &e1), &e1);
                    if kw.conds != Conds::Piecewise {
                        h2
                    } else {
                        let h1 = self.func_(Func::Log, vec![base.clone()]);
                        let ne = self.relational(Compound::Unequality, e, &self.int(-1))?;
                        self.piecewise(
                            vec![(h2, ne), (h1, self.special(crate::expr::Special::True))],
                            true,
                        )
                    }
                };
                parts.push(self.py_div(&self.py_mul(&coeff, &h)?, &a)?);
                continue;
            }
            let special = kw.special();
            if !special && let Some(h) = self.step_integrate(&g, x, &kw)? {
                parts.push(self.py_mul(&coeff, &h)?);
                continue;
            }
            if !special
                && self.is_expr_kind(
                    &g,
                    std::slice::from_ref(x),
                    crate::build_predicates::ExprKind::RationalFunction,
                ) == Some(true)
            {
                match self.ratint(&g, x, &Default::default()) {
                    Ok(r) => {
                        parts.push(self.py_mul(&coeff, &r)?);
                        continue;
                    }
                    // The other methods may still find one.
                    Err(Error::NotImplemented(_)) => {}
                    Err(e) if has_given_up(&e, &g) => {}
                    Err(e) if unported(&e) => return unported_none(),
                    Err(e) => return Err(e),
                }
            }
            let mut h: Option<Expr> = None;
            if !special {
                if let Some(h) = self.trigintegrate(&g, x, kw.conds)? {
                    parts.push(self.py_mul(&coeff, &h)?);
                    continue;
                }
                if let Some(h) = self.deltaintegrate(&g, x)? {
                    parts.push(self.py_mul(&coeff, &h)?);
                    continue;
                }
                // g(x) has at least a Singularity Function term
                if let Some(h) = self.singularityintegrate(&g, x)? {
                    parts.push(self.py_mul(&coeff, &h)?);
                    continue;
                }
                if kw.risch != Some(false) {
                    match self.risch_or_failed(&g, x, kw.conds)? {
                        Attempt::Done((h, i)) => {
                            let h = if i.is_zero() {
                                h
                            } else {
                                match self.doit_without_risch(&i)? {
                                    Some(r) => self.add_(vec![h, r]),
                                    None => return Ok(None),
                                }
                            };
                            parts.push(self.py_mul(&coeff, &h)?);
                            continue;
                        }
                        Attempt::Unported => return unported_none(),
                        Attempt::Failed => {}
                    }
                }
                // fall back to heurisch
                if kw.heurisch != Some(false) {
                    if let Some(r) = super::exp_polynomial::integrate_distributed(self, &g, x, &kw)?
                    {
                        parts.push(self.py_mul(&coeff, &r)?);
                        continue;
                    }
                    match self.heurisch_hook(&g, x, kw.conds)? {
                        Attempt::Done(r) => h = Some(r),
                        Attempt::Unported => return unported_none(),
                        Attempt::Failed => {}
                    }
                }
            }
            let mut meijer_fallback = None;
            if kw.meijerg != Some(false) && h.is_none() {
                match self.meijerint_indefinite_hook(&g, x)? {
                    (Attempt::Done(r), _) => {
                        parts.push(self.py_mul(&coeff, &r)?);
                        continue;
                    }
                    _ if let Some(r) = super::bessel::primitive(self, &g, x)? => {
                        parts.push(self.py_mul(&coeff, &r)?);
                        continue;
                    }
                    (Attempt::Unported, _) => {
                        // bela: `b**f(x)` as `exp(f(x)*log(b))` (power_exp.rs).
                        if let Some(r) = self.integrate_powers_as_exp(&g, x, &kw)? {
                            parts.push(self.py_mul(&coeff, &r)?);
                            continue;
                        }
                        if !special && let Some(r) = super::error_functions::integrate(self, &g, x)?
                        {
                            parts.push(self.py_mul(&coeff, &r)?);
                            continue;
                        }
                        return unported_none();
                    }
                    (Attempt::Failed, fallback) => meijer_fallback = fallback,
                }
            }
            if h.is_none() && manual != Some(false) {
                match self.manualintegrate_hook(&g, x)? {
                    Attempt::Done(r) if !is_integral(&r) => {
                        let mut result = r;
                        if super::has_integral(&result) && manual != Some(true) {
                            result = at_the_left_out_value(self, &result)?;
                            // Try to have other algorithms do the integrals
                            // manualintegrate can't handle. SymPy changes
                            // its `eval_kwargs` in place here.
                            kw.manual = Some(false);
                            match self.doit_integral_args(&result, &kw)? {
                                Some(r) => result = r,
                                None => return Ok(None),
                            }
                        }
                        if !super::has_integral(&result) {
                            parts.push(self.py_mul(&coeff, &result)?);
                            continue;
                        }
                    }
                    Attempt::Unported => return unported_none(),
                    _ => {}
                }
            }
            // bela: the Meijer-G answer that is repaired, or wrong somewhere
            // (meijer/branch_check.rs), only when manualintegrate found
            // nothing, and never where a value shows that it is wrong.
            if let Some(r) = meijer_fallback
                && !crate::rule_based::disproved(self, &g, x, &r)
            {
                parts.push(self.py_mul(&coeff, &r)?);
                continue;
            }
            // if we failed maybe it was because we had a product that could
            // have been expanded, so let's try an expansion of the whole
            // thing before giving up
            if h.as_ref().is_none_or(|h| h.is_zero()) && args.len() == 1 {
                let hints = crate::build::expand::Hints {
                    deep: false,
                    ..Default::default()
                };
                let f2 = self.expand_hints(&self.sincos_to_sum(f)?, &hints)?;
                if let Node::Add(_) = f2.node() {
                    return self.eval_integral(&f2, x, &kw);
                }
            }
            if h.is_none()
                && let Some(r) = self.integrate_powers_as_exp(&g, x, &kw)?
            {
                // bela: `b**f(x)` as `exp(f(x)*log(b))` (power_exp.rs),
                // once every method has failed.
                parts.push(self.py_mul(&coeff, &r)?);
                continue;
            }
            if h.is_none()
                && !special
                && let Some(r) = super::error_functions::integrate(self, &g, x)?
            {
                parts.push(self.py_mul(&coeff, &r)?);
                continue;
            }
            match h {
                None => return Ok(None),
                Some(h) => parts.push(self.py_mul(&coeff, &h)?),
            }
        }
        Ok(Some(self.add_(parts)))
    }
    fn risch_or_failed(&self, f: &Expr, x: &Expr, conds: Conds) -> Result<Attempt<(Expr, Expr)>> {
        match self.risch_integrate_hook(f, x, conds) {
            Err(e) if has_given_up(&e, f) => Ok(Attempt::Failed),
            r => r,
        }
    }
    fn doit_without_risch(&self, i: &Expr) -> Result<Option<Expr>> {
        let before = unported_hits();
        let hints = IntegralHints {
            risch: Some(false),
            ..Default::default()
        };
        let r = self.integral_doit(i, &hints)?;
        Ok((unported_hits() == before).then_some(r))
    }
    fn doit_integral_args(&self, result: &Expr, kw: &EvalKw) -> Result<Option<Expr>> {
        let before = unported_hits();
        let mut hints = kw.hints();
        hints.deep = true;
        hints.final_ = false;
        let integrals = outermost_integrals(result);
        let done = whole(|| all_or_none(integrals, |i| self.integral_doit(i, &hints)))?;
        let Some(done) = done else {
            return Ok((unported_hits() == before).then(|| result.clone()));
        };
        let mut args = vec![];
        for a in crate::order::sympy_args(result) {
            if super::has_integral(&a) {
                args.push(self.with_integrals_done(&a, &done)?);
            } else {
                args.push(a);
            }
        }
        let r = self.rebuild(result.node(), args)?;
        let eh = crate::build::expand::Hints {
            multinomial: false,
            log: false,
            power_exp: false,
            power_base: false,
            ..Default::default()
        };
        let r = self.expand_hints(&r, &eh)?;
        Ok((unported_hits() == before).then_some(r))
    }
    fn with_integrals_done(&self, e: &Expr, done: &crate::hash::ExprMap<Expr>) -> Result<Expr> {
        if let Some(value) = done.get(e) {
            return Ok(value.clone());
        }
        let args = crate::order::sympy_args(e);
        if args.is_empty() {
            return Ok(e.clone());
        }
        let new = args
            .iter()
            .map(|a| self.with_integrals_done(a, done))
            .collect::<Result<Vec<_>>>()?;
        self.rebuild(e.node(), new)
    }
    fn integral_power_match_coefficient(&self, base: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let a = self.wild("a", &[], vec![x.clone()], vec![])?;
        let b = self.wild("b", &[], vec![x.clone()], vec![])?;
        let pattern = self.add2_(&self.mul_(vec![a.clone(), x.clone()]), &b);
        let Some(matched) = self.pattern_match(base, &pattern, false)? else {
            return Ok(None);
        };
        let coefficient = matched
            .0
            .into_iter()
            .find(|(key, _)| *key == a)
            .map(|(_, value)| value)
            .ok_or_else(|| Error::KeyExpr(a))?;
        Ok(Some(coefficient))
    }
    fn step_integrate(&self, g: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>> {
        let mut factors = self.make_mul_args(g);
        let delta = |n: &Expr| matches!(n.node(), Node::Func(Func::DiracDelta, _));
        if super::has_node(g, delta) {
            return Ok(None);
        }
        let Some(at) = factors
            .iter()
            .position(|n| matches!(n.node(), Node::Func(Func::Heaviside, a) if has(&a[0], x)))
        else {
            return Ok(None);
        };
        let step = factors.remove(at);
        let Some(line) = self.linear_coeffs(&step.args()[0], std::slice::from_ref(x)) else {
            return Ok(None);
        };
        if crate::assume::facts(&line[0]).zero() != Some(false) {
            return Ok(None);
        }
        let edge = self.neg_(&self.div_(&line[1], &line[0]));
        let rest = self.integrate_kw(&self.mul_(factors), x, kw)?;
        if super::has_integral(&rest) {
            return Ok(None);
        }
        // The power rule's cases, `Ne(n, -1)` and its opposite.
        let rest = self.piecewise_fold(&rest, None)?;
        if is_piecewise(&rest) {
            let mut pairs = vec![];
            for pair in rest.args() {
                let (value, cond) = (&pair.args()[0], &pair.args()[1]);
                if has(cond, x) {
                    return Ok(None);
                }
                // `0**(n + 1)/(n + 1)` is 0 or infinite, and where `value`
                // is infinite at the step it needs no constant.
                let shift = self.subs_(value, x, &edge)?;
                let value = if infinite_part(&shift) || vanishing_power(&shift) {
                    value.clone()
                } else {
                    self.sub_(value, &shift)
                };
                pairs.push((self.mul_(vec![value, step.clone()]), cond.clone()));
            }
            return Ok(Some(self.piecewise(pairs, true)));
        }
        let shift = self.subs_(&rest, x, &edge)?;
        if infinite_part(&shift) {
            return Ok(None);
        }
        Ok(Some(self.mul_(vec![self.sub_(&rest, &shift), step])))
    }
    fn piecewise_integrate(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Expr> {
        let mut pairs = vec![];
        for pair in f.args() {
            let (e, c) = (&pair.args()[0], &pair.args()[1]);
            pairs.push((self.integrate_kw(e, x, kw)?, c.clone()));
        }
        Ok(self.piecewise(pairs, true))
    }
}

#[cfg(test)]
#[path = "dispatch/tests.rs"]
mod tests;
