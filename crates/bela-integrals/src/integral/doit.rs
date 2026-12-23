//! `Integral.doit(**hints)`: each integration in turn, from the innermost,
//! an antiderivative (`_eval_integral`) evaluated between its limits.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_series::prelude::FormalOpsContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;
use bela_sets::prelude::CalculusUtilPeriodicityContext as _;

use crate::assume::{Fact, facts};
use crate::build::concrete::is_sum;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::traverse::post_order;

use super::super::methods::Attempt;
use super::super::{has, has_node, is_integral};
use super::{Conds, EvalKw, IntegralHints};
use crate::rule_based::verify::{same_value, wrong_everywhere};

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

fn has_func(e: &Expr, fs: &[Func]) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(f, _) if fs.contains(f)))
}

fn ends_real(a: Option<&Expr>, b: &Expr) -> bool {
    let real = |e: &Expr| facts(e).extended_real() == Some(true);
    a.is_some_and(real) && real(b)
}

/// Whether `t` is a function value such as `Ei(-1)`, which would have
/// evaluated if it were infinite.
fn finite_constant(t: &Expr) -> bool {
    post_order(std::slice::from_ref(t)).iter().all(|n| {
        !matches!(
            n.node(),
            Node::Symbol(_) | Node::Special(_) | Node::Compound(..)
        ) || matches!(
            n.node(),
            Node::Special(Special::Pi | Special::ImaginaryUnit)
        )
    })
}

/// The infinite term of a sum with one, for an integral of a real function:
/// `oo + I*pi`, from a logarithm left of its pole, is `oo`.
fn infinite_part(value: Expr) -> Expr {
    if let Node::Add(terms) = value.node() {
        let mut infinite = terms.iter().filter(|t| {
            matches!(
                t.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            )
        });
        if let (Some(term), None) = (infinite.next(), infinite.next())
            && terms
                .iter()
                .all(|t| t == term || facts(t).finite() == Some(true) || finite_constant(t))
        {
            return term.clone();
        }
    }
    value
}

/// Whether `f` is real wherever it is finite: a pole keeps `facts` from
/// saying that `Abs(x)/x**2` is real.
fn real_where_finite(f: &Expr) -> bool {
    let known = facts(f);
    if known.extended_real() == Some(true) {
        return true;
    }
    match f.node() {
        Node::Add(a) | Node::Mul(a) => a.iter().all(real_where_finite),
        Node::Pow([b, p]) if facts(p).integer() == Some(true) => real_where_finite(b),
        Node::Func(Func::Piecewise, pairs) => pairs.iter().all(|p| real_where_finite(&p.args()[0])),
        Node::Func(
            Func::Exp | Func::Sin | Func::Cos | Func::Tan | Func::Sinh | Func::Cosh | Func::Tanh,
            a,
        ) => real_where_finite(&a[0]),
        _ => false,
    }
}

/// Whether the antiderivative `anti` of `f` may be a different one on each
/// side of zero: it has `Abs(x)` (from `sqrt(x**2)`) where `f` has not, or a
/// special function with a branch point at zero.
fn differs_across_zero(f: &Expr, anti: &Expr, x: &Expr) -> bool {
    let absolute = |e: &Expr| {
        has_node(
            e,
            |n| matches!(n.node(), Node::Func(Func::Abs | Func::Sign, a) if has(&a[0], x)),
        )
    };
    let branched = has_node(anti, |n| {
        matches!(
            n.node(),
            Node::Func(
                Func::Lowergamma
                    | Func::Uppergamma
                    | Func::Expint
                    | Func::Ei
                    | Func::Chi
                    | Func::Ci
                    | Func::Meijerg,
                a,
            ) if a.iter().any(|u| has(u, x))
        )
    });
    branched || absolute(anti) && !absolute(f)
}

/// An integral that is left as it is, with constant factors in front. `None` if
/// the only one is the content 1.0 that every polynomial with Floats has.
fn without_content(c: &Context, integral: &Expr) -> Result<Option<Expr>> {
    let factored = c.factor(integral, &[])?;
    let only_one = matches!(factored.node(), Node::Mul(t)
        if t.iter().any(crate::decimals::is_nearly_one));
    Ok((!only_one).then_some(factored))
}

fn value_err(m: &str) -> Error {
    Error::InvalidArgument(m.into())
}

/// The ordinary real improper integral of 1/|x| diverges when a
/// nontrivial interval reaches zero or an infinite endpoint. Each cutoff
/// diverges logarithmically; taking a primitive across zero would instead
/// cross its complex cut.
fn reciprocal_abs_divergence(c: &Context, f: &Expr, lim: &[Expr]) -> Option<Expr> {
    let [x, a, b] = lim else { return None };
    let Node::Pow([base, power]) = f.node() else {
        return None;
    };
    if power != &c.integer(-1)
        || !matches!(x.node(), Node::Symbol(_))
        || facts(x).real() == Some(false)
        || !matches!(base.node(), Node::Func(Func::Abs, args) if args.as_ref() == std::slice::from_ref(x))
    {
        return None;
    }
    let neg_inf = c.neg_oo();
    let pos_inf = c.oo();
    // Divergence depends only on the sign of a finite real endpoint. An
    // inexact literal still locates the path on the corresponding half-line.
    let finite = |v: &Expr| v.as_number().is_some() && facts(v).finite() == Some(true);
    let diverges_forward = |lo: &Expr, hi: &Expr| {
        (lo == &neg_inf && (finite(hi) || hi == &pos_inf))
            || (hi == &pos_inf && finite(lo))
            || (finite(lo)
                && finite(hi)
                && facts(lo).nonpositive() == Some(true)
                && facts(hi).nonnegative() == Some(true)
                && !(lo.is_zero() && hi.is_zero()))
    };
    if diverges_forward(a, b) {
        Some(pos_inf)
    } else if diverges_forward(b, a) {
        Some(c.neg_oo())
    } else {
        None
    }
}

/// A square-free real cubic with an interior zero supplies a simple pole in
/// its reciprocal. No symbolic primitive or expression for the root is
/// needed: the two one-sided integrals diverge with opposite signs.
fn reciprocal_cubic_pole(c: &Context, f: &Expr, lim: &[Expr]) -> Option<()> {
    use bela_polys::domain::Dom;
    use bela_polytools::prelude::*;

    let [x, a, b] = lim else { return None };
    let Node::Pow([base, power]) = f.node() else {
        return None;
    };
    if power != &c.int(-1) || a == b {
        return None;
    }
    let exact = |e: &Expr| e.as_number().filter(|n| n.is_exact())?.to_big_rational();
    let (mut lo, mut hi) = (exact(a)?, exact(b)?);
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    let Node::Add(terms) = base.node() else {
        return None;
    };
    // Cheap admission avoids converting arbitrary transcendental or
    // high-degree denominators simply to test for a cubic.
    let monomial = |e: &Expr| {
        e == x
            || matches!(e.node(), Node::Pow([v, n]) if v == x && [c.int(2), c.int(3)].contains(n))
    };
    if !terms.iter().all(|t| {
        if let Node::Mul(factors) = t.node() {
            matches!(factors.as_ref(), [p, q] if exact(p).is_some() && monomial(q) || exact(q).is_some() && monomial(p))
        } else {
            exact(t).is_some() || monomial(t)
        }
    }) {
        return None;
    }
    let p = c.as_poly_opt(base, std::slice::from_ref(x)).ok()??;
    if c.poly_degree(&p, 0) != Some(3)
        || !matches!(p.dom, Dom::ZZ | Dom::QQ)
        || !c.poly_is_sqf(&p).ok()?
        || c.subs1(base, x, a).ok()?.is_zero()
        || c.subs1(base, x, b).ok()?.is_zero()
    {
        return None;
    }
    (c.poly_count_roots(&p, Some(&(lo, None)), Some(&(hi, None)))
        .ok()?
        > 0)
    .then_some(())
}

/// Determine whether a convergence condition can be discharged using the
/// declared facts and the active native assumption scope. Refinement can
/// remove `re` under a real/sign assumption before the affine proof.
fn known_convergence(c: &Context, cond: &Expr) -> Result<bool> {
    use bela_assumptions_checked::native_conditions as scope;
    if *cond == c.boolean(true) {
        return Ok(true);
    }
    let refined = scope::refine(c, cond, &[])?;
    if scope::ask_all(c, std::slice::from_ref(&refined))? == Some(true) {
        return Ok(true);
    }
    // The affine solver may require a declared finite real domain. The
    // sign of the difference can also follow from a scoped sign premise.
    let (lo, hi) = match refined.node() {
        Node::Compound(Compound::StrictLessThan, a) => (&a[0], &a[1]),
        Node::Compound(Compound::StrictGreaterThan, a) => (&a[1], &a[0]),
        _ => return Ok(false),
    };
    let positive = c.applied(
        &c.predicate(bela_core::predicate::Pred::Positive),
        &[c.sub_r(hi, lo)?],
    );
    Ok(scope::refine(c, &positive, &[])? == c.boolean(true))
}

/// Integrate log(a+x)/(a²+x²) on [0,a] for exact positive a. Under
/// x = a*t the substitution t -> (1-t)/(1+t) reverses the endpoints
/// and preserves the measure dt/(1+t²). The two positive logarithm
/// arguments have product 2*a², so the averaged logarithm is constant.
fn reflected_log_moment(c: &Context, f: &Expr, lim: &[Expr]) -> Result<Option<Expr>> {
    let [x, lo, hi] = lim else { return Ok(None) };
    if !matches!(x.node(), Node::Symbol(_)) {
        return Ok(None);
    }
    let (a, sign) = if lo == &c.zero() {
        (hi, 1)
    } else if hi == &c.zero() {
        (lo, -1)
    } else {
        return Ok(None);
    };
    if !a.as_number().is_some_and(|n| n.is_exact()) || facts(a).positive() != Some(true) {
        return Ok(None);
    }
    let Node::Mul(factors) = f.node() else {
        return Ok(None);
    };
    let [l, r] = factors.as_ref() else {
        return Ok(None);
    };
    for (log, reciprocal) in [(l, r), (r, l)] {
        if let Node::Func(Func::Log, args) = log.node()
            && let [arg] = args.as_ref()
            && let Node::Pow([denominator, exponent]) = reciprocal.node()
            && exponent == &c.int(-1)
            && arg == &c.add_r(vec![a.clone(), x.clone()])?
        {
            let two = c.int(2);
            let a_square = c.pow_r(a, &two)?;
            if denominator == &c.add_r(vec![a_square.clone(), c.pow_r(x, &two)?])? {
                let logarithm = c.func_r(Func::Log, vec![c.mul_r(vec![two, a_square])?])?;
                let numerator = c.mul_r(vec![c.int(sign), c.pi(), logarithm])?;
                return Ok(Some(
                    c.div_r(&numerator, &c.mul_r(vec![c.int(8), a.clone()])?)?,
                ));
            }
        }
    }
    Ok(None)
}

/// Use the definite integral's endpoint conditions rather than those of
/// an indefinite primitive. The positive real bound fixes the power branch.
fn parametric_endpoint(
    c: &Context,
    original: &Expr,
    f: &Expr,
    lim: &[Expr],
    conds: Conds,
) -> Result<Option<Expr>> {
    let [x, lo, hi] = lim else { return Ok(None) };
    let finite = hi.as_number().is_some_and(|n| n.is_exact()) && facts(hi).positive() == Some(true);
    if !lo.is_zero() || !(finite || *hi == c.oo()) {
        return Ok(None);
    }
    let (coefficients, factors): (Vec<_>, Vec<_>) =
        c.make_mul_args(f).into_iter().partition(|t| !has(t, x));
    let coefficient = c.mul_r(coefficients)?;
    if !coefficient.as_number().is_some_and(|n| n.is_exact()) && !finite_parameter(c, &coefficient)
    {
        return Ok(None);
    }
    let truth = c.special(Special::True);
    let zero = c.zero();
    let one = c.one();
    let gt = |a: &Expr, b: &Expr| c.relational(Compound::StrictGreaterThan, a, b);
    let eq = |a: &Expr, b: &Expr| c.relational(Compound::Equality, a, b);
    let scaled = |v: Expr| c.mul_r(vec![coefficient.clone(), v]);
    let linear = |v: &Expr| c.linear_coeffs(v, std::slice::from_ref(x));
    let convergence = |value: Expr, cond: Expr, pairs: &mut Vec<_>| -> Result<Option<Expr>> {
        if conds == Conds::None || known_convergence(c, &cond)? {
            Ok(Some(value))
        } else if conds == Conds::Separate {
            Ok(Some(c.tuple_(vec![value, cond])))
        } else {
            pairs.push((value, cond));
            Ok(None)
        }
    };
    let mut pairs = Vec::new();
    if facts(&coefficient).zero().is_none() {
        pairs.push((zero.clone(), eq(&coefficient, &zero)?));
    }
    // On real divergent fibers, only a nonzero real scalar has a signed
    // infinity. Keep oscillatory and non-real divergent fibers unevaluated.
    let signed = |pairs: &mut Vec<(Expr, Expr)>, region: Expr, positive: bool| -> Result<()> {
        let re = c.re_(&coefficient);
        let real = eq(&c.im_(&coefficient), &zero)?;
        for (value, sign) in [
            (if positive { c.oo() } else { c.neg_oo() }, gt(&re, &zero)?),
            (if positive { c.neg_oo() } else { c.oo() }, gt(&zero, &re)?),
        ] {
            pairs.push((
                value,
                c.and_or(true, vec![region.clone(), real.clone(), sign])?,
            ));
        }
        Ok(())
    };
    if finite && let [left, right] = factors.as_slice() {
        for (pow, log) in [(left, right), (right, left)] {
            if let Node::Pow([base, b]) = pow.node()
                && base == x
                && finite_parameter(c, b)
                && matches!(log.node(), Node::Func(Func::Log, args) if args.as_ref() == std::slice::from_ref(x))
            {
                let p = c.add_r(vec![b.clone(), one.clone()])?;
                let log_hi = c.func_r(Func::Log, vec![hi.clone()])?;
                let moment = c.mul_r(vec![
                    c.div_r(&c.pow_r(hi, &p)?, &p)?,
                    c.sub_r(&log_hi, &c.div_r(&one, &p)?)?,
                ])?;
                if let Some(value) =
                    convergence(scaled(moment)?, gt(&c.re_(&p), &zero)?, &mut pairs)?
                {
                    return Ok(Some(value));
                }
                signed(&mut pairs, eq(&c.im_(b), &zero)?, false)?;
                pairs.push((original.clone(), truth));
                return Ok(Some(c.piecewise(pairs, true)));
            }
        }
    }
    let [dependent] = factors.as_slice() else {
        return Ok(None);
    };
    match dependent.node() {
        Node::Pow([base, b]) if base == x && finite && finite_parameter(c, b) => {
            let p = c.add_r(vec![b.clone(), one.clone()])?;
            if let Some(value) = convergence(
                scaled(c.div_r(&c.pow_r(hi, &p)?, &p)?)?,
                gt(&c.re_(&p), &zero)?,
                &mut pairs,
            )? {
                return Ok(Some(value));
            }
            if facts(&coefficient).positive() == Some(true) {
                pairs.push((c.oo(), eq(&c.im_(b), &zero)?));
            }
        }
        Node::Pow([base, b]) if finite && b == &c.int(-2) && conds == Conds::Piecewise => {
            let Some(p) = linear(base) else {
                return Ok(None);
            };
            let rate = &p[0];
            if !p[1].is_one() || !finite_parameter(c, rate) {
                return Ok(None);
            }
            // A pole lies on [0,H] iff the rate is real and rate <= -1/H.
            let no_pole = c.and_or(
                false,
                vec![
                    c.relational(Compound::Unequality, &c.im_(rate), &zero)?,
                    gt(&c.re_(rate), &c.div_r(&c.int(-1), hi)?)?,
                ],
            )?;
            let den = c.add_r(vec![one.clone(), c.mul_r(vec![hi.clone(), rate.clone()])?])?;
            pairs.push((c.div_r(&scaled(hi.clone())?, &den)?, no_pole));
            signed(&mut pairs, truth.clone(), true)?;
        }
        Node::Func(func @ (Func::Exp | Func::Cos), a) if conds == Conds::Piecewise => {
            let Some(parts) = linear(&a[0]) else {
                return Ok(None);
            };
            let b = &parts[0];
            if !parts[1].is_zero() || !finite_parameter(c, b) {
                return Ok(None);
            }
            if finite {
                let hb = c.mul_r(vec![hi.clone(), b.clone()])?;
                let numerator = if *func == Func::Exp {
                    c.sub_r(&c.func_r(Func::Exp, vec![hb])?, &one)?
                } else {
                    c.func_r(Func::Sin, vec![hb])?
                };
                pairs.push((
                    scaled(c.div_r(&numerator, b)?)?,
                    c.relational(Compound::Unequality, b, &zero)?,
                ));
                pairs.push((scaled(hi.clone())?, truth.clone()));
            } else if *func == Func::Exp {
                pairs.push((scaled(c.div_r(&c.int(-1), b)?)?, gt(&zero, &c.re_(b))?));
                if facts(&coefficient).positive() == Some(true) {
                    pairs.push((c.oo(), eq(&c.im_(b), &zero)?));
                }
            } else {
                return Ok(None);
            }
        }
        _ => return Ok(None),
    }
    pairs.push((original.clone(), truth));
    Ok(Some(c.piecewise(pairs, true)))
}
/// Exact affine coefficient in one parameter, with no extended-number
/// assumptions. Avoid singular coefficients and noncommutative products.
fn finite_parameter(c: &Context, e: &Expr) -> bool {
    let symbols = c.free_symbols(e);
    let Some(a) = symbols.iter().next() else {
        return false;
    };
    symbols.len() == 1
        && matches!(a.node(), Node::Symbol(s) if s.given().is_empty() || facts(a).finite() == Some(true))
        && c.linear_coeffs(e, std::slice::from_ref(a))
            .is_some_and(|parts| {
                parts
                    .iter()
                    .all(|v| v.as_number().is_some_and(|n| n.is_exact()))
            })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntegralDoitContext {
    /// `Integral.doit(**hints)`.
    fn integral_doit(&self, e: &Expr, hints: &IntegralHints) -> Result<Expr>;
}

impl IntegralDoitContext for crate::Context {
    fn integral_doit(&self, e: &Expr, hints: &IntegralHints) -> Result<Expr> {
        crate::install();
        self.check(e)?;
        if !is_integral(e) {
            return Err(value_err("not an Integral"));
        }
        if !hints.integrals {
            return Ok(e.clone());
        }
        if !crate::rule_based::is_suspended() && e.args()[1..].iter().any(|l| l.args().len() > 1) {
            return crate::rule_based::suspended(|| self.integral_doit(e, hints));
        }
        // A defined function (haversine, a formula function) is integrated
        // through its definition.
        let unfolded = self.unfold_all_definitions(e)?;
        if unfolded != *e && is_integral(&unfolded) {
            return self.integral_doit(&unfolded, hints);
        }
        let mut h = hints.clone();
        let chosen = [h.manual, h.meijerg, h.risch, h.heurisch]
            .iter()
            .filter(|m| **m == Some(true))
            .count();
        if chosen > 1 {
            return Err(value_err(
                "At most one of manual, meijerg, risch, heurisch can be True",
            ));
        }
        let off = Some(false);
        if h.manual == Some(true) {
            (h.meijerg, h.risch, h.heurisch) = (off, off, off);
        } else if h.meijerg == Some(true) {
            (h.manual, h.risch, h.heurisch) = (off, off, off);
        } else if h.risch == Some(true) {
            (h.manual, h.meijerg, h.heurisch) = (off, off, off);
        } else if h.heurisch == Some(true) {
            (h.manual, h.meijerg, h.risch) = (off, off, off);
        }
        let kw = EvalKw {
            meijerg: h.meijerg,
            risch: h.risch,
            manual: h.manual,
            heurisch: h.heurisch,
            conds: h.conds,
        };
        let args = e.args();
        let limits = &args[1..];
        // `self.func`: the class of `e` (`NonElementaryIntegral` stays one).
        let kind = match e.node() {
            Node::Compound(k, _) => *k,
            _ => Compound::Integral,
        };
        if h.risch == Some(true) && limits.iter().any(|l| l.args().len() > 1) {
            return Err(value_err(
                "risch=True is only allowed for indefinite integrals.",
            ));
        }
        super::check_zero_base_domain(&args[0], limits)?;
        // `if self.is_zero`: an error raised while deciding it (e.g. the
        // RecursionError of arg(erfi(I))) propagates out of doit.
        let pending =
            || crate::build::deferred_error_pending() || crate::build::func::eval_error_pending();
        let before = pending();
        let zero = facts(e).zero();
        if !before
            && pending()
            && let Some(err) = crate::build::take_pending_error()
        {
            return Err(err);
        }
        if zero == Some(true) {
            return Ok(self.zero());
        }
        if let [lim] = limits
            && chosen == 0
        {
            if reciprocal_cubic_pole(self, &args[0], lim.args()).is_some() {
                return Ok(self.nan());
            }
            if let Some(result) = reciprocal_abs_divergence(self, &args[0], lim.args()) {
                return Ok(result);
            }
            if let Some(result) = reflected_log_moment(self, &args[0], lim.args())? {
                return Ok(result);
            }
            if let Some(result) = parametric_endpoint(self, e, &args[0], lim.args(), h.conds)? {
                return Ok(result);
            }
        }
        let variables: Vec<Expr> = limits.iter().map(|l| l.args()[0].clone()).collect();
        if is_sum(&args[0]) {
            let sum = &args[0];
            let sl = sum.args()[1].args();
            if variables.iter().any(|v| sl.contains(v)) {
                return Err(value_err(
                    "Limit of the sum cannot be an integration variable.",
                ));
            }
            if sl[1..].iter().any(|l| facts(l).infinite() == Some(true)) {
                return Ok(e.clone());
            }
            let inner = self.integral_(&sum.args()[0], limits.to_vec())?;
            let inner = if is_integral(&inner) {
                self.integral_doit(&inner, &IntegralHints::default())?
            } else {
                inner
            };
            let s = self.limits_new_(Compound::Sum, &inner, sum.args()[1..].to_vec(), 1)?;
            return if is_sum(&s) {
                self.limits_doit(&s, true)
            } else {
                Ok(s)
            };
        }
        let mut function = self.heaviside_default(&args[0])?;
        if h.deep {
            function = self.doit(&function)?;
        }
        // hacks to handle special cases: an explicit matrix integrates
        // elementwise
        if bela_matrices::expressions::class(&function)
            == Some(bela_matrices::MatClass::ImmutableDenseMatrix)
        {
            let mut m = crate::matrix_node::to_matrix(&function)?;
            for entry in m.data.iter_mut() {
                let i = self.limits_new_(kind, entry, limits.to_vec(), 1)?;
                *entry = if is_integral(&i) {
                    self.integral_doit(&i, hints)?
                } else {
                    i
                };
            }
            return Ok(crate::matrix_node::from_matrix(self, &m));
        }
        if facts(&function).zero() == Some(true) {
            return Ok(self.zero());
        }
        // Definite integrals with Floats in the integrand or the limits: the
        // methods for them lose residues and limits to rounding errors.
        if limits.iter().any(|l| l.args().len() > 1)
            && let Some(decimals) = crate::decimals::exact_whole(self, e)
        {
            let (value, used) = bela_par::work::limited(crate::decimals::WORK, || {
                self.integral_doit(&decimals.exact, hints)
            });
            if let Ok(value) = value
                && used.is_some()
            {
                if crate::undefined(&value) {
                    return Ok(value);
                }
                let solved =
                    |v: &Expr| !post_order(std::slice::from_ref(v)).iter().any(is_integral);
                if solved(&value)
                    && let Some(rounded) = decimals.rounded(self, &value)
                {
                    // With Floats throughout, the value has them wherever SymPy
                    // has: taken when it is the same number.
                    let (floats, used) = bela_par::work::limited(crate::decimals::WORK, || {
                        crate::decimals::as_they_are(|| self.integral_doit(e, hints))
                    });
                    if let Ok(floats) = floats
                        && used.is_some()
                        && solved(&floats)
                        && !crate::undefined(&floats)
                        && same_value(self, &value, &floats)
                    {
                        return Ok(floats);
                    }
                    let _ = crate::build::take_pending_error();
                    return Ok(rounded);
                }
            }
            let _ = crate::build::take_pending_error();
        }
        let default_indefinite_search = kind == Compound::Integral
            && h.conds == Conds::Piecewise
            && [h.manual, h.meijerg, h.risch, h.heurisch]
                .iter()
                .all(Option::is_none);
        if let [limit] = limits
            && let [x] = limit.args()
            && default_indefinite_search
        {
            let decimals = crate::decimals::exact(self, &function, x);
            let exact = decimals.as_ref().map_or(&function, |d| &d.exact);
            if crate::rule_based::applies(exact, x) {
                let others = |f: &Expr| {
                    if *f == function {
                        return self.integral_doit(e, hints);
                    }
                    let i = self.limits_new_(kind, f, limits.to_vec(), 1)?;
                    if is_integral(&i) {
                        self.integral_doit(&i, hints)
                    } else {
                        Ok(i)
                    }
                };
                return crate::rule_based::integrate_first(
                    self,
                    &function,
                    decimals.as_ref(),
                    x,
                    others,
                );
            }
            use crate::{rational_gaussian as gaussian, trig_substitution as trig};
            match trig::integrate(self, &function, x)? {
                trig::Attempt::Primitive(value) => return Ok(value),
                trig::Attempt::Hold => {
                    return self.limits_new_(kind, &function, limits.to_vec(), 1);
                }
                trig::Attempt::Miss => (),
            }
            match gaussian::integrate(self, &function, x)? {
                gaussian::Attempt::Primitive(value) => return Ok(value),
                gaussian::Attempt::Hold => {
                    return self.limits_new_(kind, &function, limits.to_vec(), 1);
                }
                gaussian::Attempt::Miss => (),
            }
        }
        // A formal power series integrates itself.
        if bela_series::formal::fps_class(&function).is_some() {
            if limits.len() > 1 {
                return Err(Error::NotImplemented(String::new()));
            }
            let xab = &limits[0];
            return if xab.args().len() > 1 {
                self.fps_integrate(&function, None, Some(xab))
            } else {
                self.fps_integrate(&function, Some(&xab.args()[0]), None)
            };
        }
        // Definite integrals over a nonnegative, nonpositive or real range
        // get a variable with that assumption.
        let mut reps: ExprMap<Expr> = ExprMap::default();
        // Zero can be an end of the range, which matters only to a delta
        // there: `DiracDelta(x)` is 0 for a positive `x`.
        let (above, below) = if has_func(&function, &[Func::DiracDelta]) {
            (Fact::Nonnegative, Fact::Nonpositive)
        } else {
            (Fact::Positive, Fact::Negative)
        };
        for xab in limits {
            let l = xab.args();
            if l.len() != 3 {
                continue;
            }
            let (x, ab) = (&l[0], &l[1..]);
            let all = |f: Fact| ab.iter().all(|i| crate::assume::ask(i, f) == Some(true));
            let d = if all(Fact::Nonnegative) && facts(x).nonnegative() != Some(true) {
                Some(above)
            } else if all(Fact::Nonpositive) && facts(x).nonpositive() != Some(true) {
                Some(below)
            } else if all(Fact::Real) && facts(x).real() != Some(true) {
                Some(Fact::Real)
            } else {
                None
            };
            if let Some(f) = d {
                reps.insert(x.clone(), self.dummy(None, &[(f, true)], None)?);
            }
        }
        if !reps.is_empty() {
            let undo: ExprMap<Expr> = reps.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
            let replaced = self.xreplace_one(e, &reps);
            let did = if is_integral(&replaced) {
                self.integral_doit(&replaced, hints)?
            } else {
                self.doit(&replaced)?
            };
            return Ok(self.xreplace_one(&did, &undo));
        }
        // bela: many constant symbols collapsed into a few fresh
        // constants (collapse.rs); the ordinary path if that is not done.
        // Its errors and unevaluated integrals are dropped, so that no fresh
        // constant reaches the caller.
        if let [limit] = limits
            && kind == Compound::Integral
            && chosen == 0
            && !pending()
            && let Some(collapsed) =
                crate::collapse::collapse(self, &function, &limit.args()[0], &limit.args()[1..])?
        {
            let i = self.limits_new_(kind, &collapsed.integrand, vec![limit.clone()], 1)?;
            let done = if is_integral(&i) {
                self.integral_doit(&i, hints)
            } else {
                Ok(i)
            };
            match done {
                Ok(done)
                    if !pending()
                        && !post_order(std::slice::from_ref(&done))
                            .iter()
                            .any(is_integral) =>
                {
                    return Ok(self.xreplace_one(&done, &collapsed.back));
                }
                _ => {
                    let _ = crate::build::take_pending_error();
                }
            }
        }
        let mut undone: Vec<Expr> = vec![];
        let mut ulj = ExprSet::default();
        for xab in limits {
            let l = xab.args();
            let x = &l[0];
            let uli: ExprSet = match l.len() {
                1 => [x.clone()].into_iter().collect(),
                2 => self.free_symbols(&l[1]),
                _ => {
                    let mut s = self.free_symbols(&l[1]);
                    s.extend(self.free_symbols(&l[2]));
                    s
                }
            };
            if ulj.contains(x) || undone.iter().any(|v| uli.contains(&v.args()[0])) {
                undone.push(xab.clone());
                ulj.extend(uli);
                function = self.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                if let Some(factored) = without_content(self, &function)?
                    && !is_integral(&factored)
                {
                    function = factored;
                }
                continue;
            }
            let real_ext = |b: &Expr| facts(b).extended_real() == Some(true);
            if has_func(&function, &[Func::Abs, Func::Sign])
                && ((l.len() < 3 && l.iter().all(real_ext))
                    || (l.len() == 3
                        && l[1..]
                            .iter()
                            .all(|b| real_ext(b) && facts(b).infinite() != Some(true))))
            {
                let xr = self.dummy(Some("xr"), &[(Fact::Real, true)], None)?;
                let f = self.xreplace1(&function, x, &xr);
                let f = self.rewrite(&f, crate::rewrite::Target::Piecewise)?;
                function = self.xreplace1(&f, &xr, x);
            } else if l.len() == 3
                && has_func(&function, &[Func::Heaviside])
                && !has_func(&function, &[Func::DiracDelta])
                && l[1..]
                    .iter()
                    .all(|b| real_ext(b) && facts(b).infinite() != Some(true))
            {
                let xr = self.dummy(Some("xr"), &[(Fact::Real, true)], None)?;
                let f = self.xreplace1(&function, x, &xr);
                let steps = post_order(std::slice::from_ref(&f));
                if steps.iter().all(
                    |n| !matches!(n.node(), Node::Func(Func::Heaviside, u) if !real_ext(&u[0])),
                ) {
                    let f = self.rewrite(&f, crate::rewrite::Target::Piecewise)?;
                    function = self.xreplace1(&f, &xr, x);
                }
            } else if has_func(&function, &[Func::Min, Func::Max]) {
                function = self.rewrite(&function, crate::rewrite::Target::Piecewise)?;
            }
            if has_func(&function, &[Func::Piecewise]) && !is_piecewise(&function) {
                function = self.piecewise_fold(&function, None)?;
            }
            if limits.len() > 1
                && l.len() == 1
                && default_indefinite_search
                && let Node::Mul(factors) = function.node()
                && has_func(&function, &[Func::Sin, Func::Cos])
                && crate::assume::commutes(&function)
            {
                // A separable coefficient in another integration variable
                // is constant for this limit. Apply the same exact trig
                // substitution as for a standalone integral, without
                // reordering limits or treating a held factor as zero.
                let (dependent, independent): (Vec<_>, Vec<_>) =
                    factors.iter().cloned().partition(|factor| has(factor, x));
                if let crate::trig_substitution::Attempt::Primitive(primitive) =
                    crate::trig_substitution::integrate(self, &self.mul(dependent)?, x)?
                {
                    function = self.mul(
                        independent
                            .into_iter()
                            .chain([primitive])
                            .collect::<Vec<_>>(),
                    )?;
                    continue;
                }
            }
            let eval_primitive = |f: &Expr| {
                let conditional = crate::meijer::conditional_count();
                let declined = crate::meijer::declined_count();
                match self.eval_integral(f, x, &kw) {
                    // Keep the ordinary result and later methods when they
                    // work. If Meijer only found a positive-parameter
                    // formula, try a branch-preserving one for this
                    // indefinite integral. A definite integral also needs
                    // continuity across the interval and is not repaired here.
                    Ok(None)
                        if l.len() == 1
                            && limits.len() == 1
                            && kw.meijerg != Some(false)
                            && (crate::meijer::conditional_count() != conditional
                                || crate::meijer::declined_count() != declined) =>
                    {
                        if crate::meijer::conditional_count() != conditional
                            && let Some(answer) = self.meijer_repair_binomial_phase(f, x)?
                        {
                            return Ok(Some(answer));
                        }
                        self.meijer_repair_binomial_resonance(f, x)
                    }
                    // The automatically inferred Gaussian coefficient field
                    // can reject an intermediate symbolic coefficient. That
                    // rules out this primitive, not the user's integrand.
                    Err(Error::Polynomial(m))
                        if m.starts_with("CoercionFailed: ") && m.ends_with(" is not Gaussian") =>
                    {
                        Ok(None)
                    }
                    r => r,
                }
            };
            // An antiderivative without a value is none.
            let usable = |r: Result<Option<Expr>>, f: &Expr| {
                r.map(|a| a.filter(|a: &Expr| !crate::undefined(a) || crate::undefined(f)))
            };
            let solved = |a: &Expr| !post_order(std::slice::from_ref(a)).iter().any(is_integral);
            // The methods do better with exact numbers for the Floats, and
            // some of them are wrong with Floats.
            let eval_primitive = |f: &Expr| {
                let Some(decimals) = crate::decimals::exact(self, f, x) else {
                    return usable(eval_primitive(f), f);
                };
                let exact = &decimals.exact;
                let (answer, used) = bela_par::work::limited(crate::decimals::WORK, || {
                    usable(eval_primitive(exact), exact)
                });
                let right = |f: &Expr, a: &Expr| {
                    let close = crate::decimals::without_floats(self, a);
                    !decimals.can_be_checked() || !wrong_everywhere(self, f, x, &close)
                };
                if let Ok(Some(a)) = answer
                    && used.is_some()
                    && solved(&a)
                    && let Some(a) = decimals.rounded(self, &a)
                    && right(exact, &a)
                {
                    return Ok(Some(decimals.whole(self, a)));
                }
                let _ = crate::build::take_pending_error();
                let found = usable(eval_primitive(f), f)?
                    .map(|a| crate::decimals::plain_conditions(self, &a));
                // Not the integral itself with rounded coefficients, unless it is
                // known to have no elementary answer.
                let unchanged = |a: &Expr| {
                    matches!(a.node(), Node::Compound(Compound::Integral, _))
                        || matches!(a.node(), Node::Mul(t) if t.iter().all(|t| is_integral(t) || !has(t, x)))
                };
                Ok(found.filter(|a| {
                    if solved(a) {
                        right(&crate::decimals::without_floats(self, f), a)
                    } else {
                        !unchanged(a)
                    }
                }))
            };
            let mut antideriv: Option<Expr>;
            if is_piecewise(&function) {
                antideriv = if l.len() == 1 {
                    Some(self.piecewise_eval_integral(&function, x, &kw)?)
                } else {
                    let on_interval = match l {
                        [_, a, b] => self.pw_restrict_periodic(&function, x, a, b)?,
                        _ => function.clone(),
                    };
                    eval_primitive(&on_interval)?
                };
            } else {
                let mut meijerg1 = h.meijerg;
                if h.meijerg != Some(false)
                    && l.len() == 3
                    && real_ext(&l[1])
                    && real_ext(&l[2])
                    && (l[1..]
                        .iter()
                        .any(|b| has(b, &self.oo()) || has(b, &self.neg_oo())))
                {
                    if let Some(r) = self.try_meijerg(&function, l, limits.len(), h.conds)? {
                        function = r;
                        continue;
                    }
                    meijerg1 = Some(false);
                }
                if meijerg1 == Some(false) && h.meijerg == Some(true) {
                    antideriv = None;
                } else {
                    antideriv = eval_primitive(&function)?;
                    if antideriv.is_none() && h.meijerg == Some(true) {
                        if let Some(r) = self.try_meijerg(&function, l, limits.len(), h.conds)? {
                            function = r;
                            continue;
                        }
                    }
                }
            }
            if h.final_
                && l.len() > 1
                && let Some(a) = &antideriv
                && !is_integral(a)
            {
                antideriv = Some(self.atan_tan_continuity(a, x)?);
            }
            let Some(antideriv) = antideriv else {
                let i = self.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                let held = without_content(self, &i)?.unwrap_or(i);
                if l.len() == 3 && !has_func(&function, &[Func::Abs, Func::Sign]) {
                    let done = self.integrate_new_absolute_values(&held, l, hints)?;
                    if !post_order(std::slice::from_ref(&done))
                        .iter()
                        .any(is_integral)
                    {
                        function = done;
                        continue;
                    }
                }
                undone.push(xab.clone());
                function = held;
                // Once more: the factors that came out may split the integrand.
                if let Some(factored) = without_content(self, &function)?
                    && !is_integral(&factored)
                {
                    function = factored;
                }
                continue;
            };
            if l.len() == 1 {
                function = self.meijer_guard_indefinite_binomial(&function, x, antideriv)?;
                continue;
            }
            let (mut a, mut b) = if l.len() == 3 {
                (Some(l[1].clone()), l[2].clone())
            } else {
                (None, l[1].clone())
            };
            if h.deep {
                a = a.map(|a| self.doit(&a)).transpose()?;
                b = self.doit(&b)?;
            }
            if let Some(a) = &a
                && let zero = self.zero()
                && (self.is_lt(a, &zero) == Some(true) && self.is_lt(&zero, &b) == Some(true)
                    || self.is_lt(&b, &zero) == Some(true) && self.is_lt(&zero, a) == Some(true))
                && differs_across_zero(&function, &antideriv, x)
            {
                let mut sides = vec![];
                for (p, q) in [(a, &zero), (&zero, &b)] {
                    let limits = self.tuple(&[x.clone(), p.clone(), q.clone()])?;
                    // A new variable, so that its sign can be assumed.
                    let t = self.dummy(None, &[], None)?;
                    let side = self.limits_new_(kind, &function, vec![limits], 1)?;
                    let side = self.xreplace1(&side, x, &t);
                    sides.push(if is_integral(&side) {
                        self.integral_doit(&side, hints)?
                    } else {
                        side
                    });
                }
                if !post_order(&sides).iter().any(is_integral) {
                    let value = self.add_(sides);
                    function = if real_where_finite(&function) {
                        infinite_part(value)
                    } else {
                        value
                    };
                    continue;
                }
            }
            if let Some(a) = &a
                && crate::build::compare::is_comparable(a)
                && crate::build::compare::is_comparable(&b)
                && super::binomial::leaves_disk(self, &antideriv, x, a, &b)?
            {
                if let Some(value) = super::binomial::definite(self, &function, x, a, &b)? {
                    function = value;
                } else {
                    undone.push(xab.clone());
                    function = self.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                }
                continue;
            }
            let ends: Vec<&Expr> = a.iter().chain([&b]).collect();
            let evaluated = self
                .eval_antiderivative(&function, &antideriv, x, a.as_ref(), &b)
                .and_then(|(value, cond)| {
                    if has_func(&antideriv, &[Func::Piecewise]) {
                        let mut conds = vec![];
                        for at in ends {
                            conds.extend(self.integrable_at(&function, x, at)?);
                        }
                        let value = if cond.is_some() || conds.is_empty() {
                            value
                        } else {
                            let u = self.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                            self.where_integrable(value, self.and_or(true, conds)?, u)?
                        };
                        return Ok((value, cond));
                    }
                    let mut conds: Vec<Expr> = cond.into_iter().collect();
                    for at in ends {
                        conds.extend(self.integrable_at(&function, x, at)?);
                    }
                    Ok(if conds.is_empty() {
                        (value, None)
                    } else {
                        (value, Some(self.and_or(true, conds)?))
                    })
                });
            let evaluated = evaluated.map(|(value, cond)| {
                let on_line = ends_real(a.as_ref(), &b) && real_where_finite(&function);
                (if on_line { infinite_part(value) } else { value }, cond)
            });
            match evaluated {
                Ok((f, None)) => {
                    function = if l.len() == 3 && !has_func(&function, &[Func::Abs, Func::Sign]) {
                        self.integrate_new_absolute_values(&f, l, hints)?
                    } else {
                        f
                    };
                }
                // Right only while parameter-dependent singularities stay
                // outside the interval: otherwise the integral unevaluated.
                Ok((f, Some(cond))) => {
                    function = if h.conds == Conds::None || known_convergence(self, &cond)? {
                        f
                    } else if h.conds == Conds::Separate && limits.len() == 1 {
                        self.tuple_(vec![f, cond])
                    } else {
                        let u = self.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                        self.piecewise(vec![(f, cond), (u, self.special(Special::True))], true)
                    };
                }
                // SymPy's `NotImplementedError` (which bela's limits report as
                // `Unsupported`): the integral stays unevaluated.
                Err(Error::NotImplemented(_) | Error::Unsupported(_)) => {
                    undone.push(xab.clone());
                    function = self.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                    if let Some(factored) = without_content(self, &function)?
                        && !is_integral(&factored)
                    {
                        function = factored;
                    }
                }
                Err(err) => return Err(err),
            }
        }
        Ok(function)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntegralDoitContextInternal {
    /// The antiderivative between the limits: indefinite integrals in it
    /// get the limits, Piecewise terms and the others are evaluated by
    /// `_eval_interval`. The condition, if any, is when the value holds
    /// (parameter-dependent singularities stay outside the interval). `f`
    /// is the integrand.
    fn eval_antiderivative(
        &self,
        f: &Expr,
        anti: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: &Expr,
    ) -> Result<(Expr, Option<Expr>)>;
    /// The condition for `f` to be integrable at the finite end `at`, when
    /// `f` is `(x - at)**p` with a symbolic `p` times something finite and
    /// nonzero there: `re(p) > -1`. `None` when it is known to hold, and for
    /// other integrands.
    fn integrable_at(&self, f: &Expr, x: &Expr, at: &Expr) -> Result<Option<Expr>>;
    /// The Piecewise `value` with its finite values kept only where `cond`
    /// holds, and `otherwise` as the last resort.
    fn where_integrable(&self, value: Expr, cond: Expr, otherwise: Expr) -> Result<Expr>;
    /// Whether `f` has absolute values or signs of functions of `x`, all of
    /// them periodic in `x`.
    fn periodic_absolute_values(&self, f: &Expr, x: &Expr) -> Result<bool>;
    /// `f` with every integral over the finite real interval `limits` whose
    /// integrand has only periodic absolute values or signs evaluated.
    /// Integration can introduce one by simplifying (`sqrt(sin(x)**2*y)`);
    /// its pieces are known on the interval, but not over the reals, where
    /// there are infinitely many.
    fn integrate_new_absolute_values(
        &self,
        f: &Expr,
        limits: &[Expr],
        hints: &IntegralHints,
    ) -> Result<Expr>;
    /// `try_meijerg(function, xab)` of `doit`.
    fn try_meijerg(
        &self,
        f: &Expr,
        l: &[Expr],
        nlimits: usize,
        conds: Conds,
    ) -> Result<Option<Expr>>;
    /// `Heaviside(a, H0)` with `2*H0 != 1` becomes `Heaviside(a)`.
    fn heaviside_default(&self, f: &Expr) -> Result<Expr>;
}

impl IntegralDoitContextInternal for crate::Context {
    fn eval_antiderivative(
        &self,
        integrand: &Expr,
        anti: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: &Expr,
    ) -> Result<(Expr, Option<Expr>)> {
        let is_indef =
            |g: &Expr| is_integral(g) && g.args()[1..].iter().any(|l| l.args() == [x.clone()]);
        let (mut integrals, mut others, mut pws) = (vec![], vec![], vec![]);
        for f in match anti.node() {
            Node::Add(_) => crate::order::sympy_args(anti),
            _ => vec![anti.clone()],
        } {
            let factors = self.make_mul_args(&f);
            if factors.iter().any(is_indef) {
                integrals.push(f);
            } else if factors.iter().any(is_piecewise) {
                pws.push(self.piecewise_fold(&f, None)?);
            } else {
                others.push(f);
            }
        }
        let mut uneval = vec![];
        for f in integrals {
            let mut args = vec![];
            for g in self.make_mul_args(&f) {
                args.push(if is_indef(&g) {
                    self.limits_eval_interval(&g, x, a, Some(b))?
                } else {
                    g
                });
            }
            uneval.push(self.mul_(args));
        }
        let uneval = self.add_(uneval);
        let others = self.add_(others);
        let (evalued, cond) = match others.node() {
            Node::Func(Func::Piecewise, _) => (self.eval_interval(&others, x, a, Some(b))?, None),
            Node::Compound(k, _) if k.has_limits() => {
                (self.eval_interval(&others, x, a, Some(b))?, None)
            }
            _ => {
                let followed = match a {
                    Some(a) if uneval.is_zero() && pws.is_empty() => {
                        self.eval_followed(integrand, &others, x, a, b)?
                    }
                    _ => None,
                };
                match followed {
                    Some(value) => (value, None),
                    None => self.expr_eval_interval_cond(&others, x, a, Some(b))?,
                }
            }
        };
        let pw = self.piecewise_fold(&self.add_(pws), None)?;
        let evalued_pw = self.eval_interval(&pw, x, a, Some(b))?;
        Ok((self.add_(vec![uneval, evalued, evalued_pw]), cond))
    }
    fn integrable_at(&self, f: &Expr, x: &Expr, at: &Expr) -> Result<Option<Expr>> {
        if facts(at).finite() != Some(true) {
            return Ok(None);
        }
        let mut order = vec![];
        let mut symbolic = false;
        for t in self.make_mul_args(f) {
            let value = self.subs_(&t, x, at)?;
            let (base, power) = self.as_base_exp(&t);
            if !has(&power, x)
                && has(&base, x)
                && facts(&self.subs_(&base, x, at)?).zero() == Some(true)
            {
                // A simple zero of the base.
                let slope = self.subs_(&self.diff1(&base, x)?, x, at)?;
                if facts(&slope).zero() != Some(false) || facts(&slope).finite() != Some(true) {
                    return Ok(None);
                }
                symbolic |= !crate::assume::is_number(&power);
                order.push(power);
            } else if facts(&value).finite() != Some(true) || facts(&value).zero() != Some(false) {
                return Ok(None);
            }
        }
        if !symbolic {
            return Ok(None);
        }
        let order = self.re_(&self.add_(order));
        let cond = self.relational(Compound::StrictGreaterThan, &order, &self.int(-1))?;
        Ok((!matches!(cond.node(), Node::Special(Special::True))).then_some(cond))
    }
    fn where_integrable(&self, value: Expr, cond: Expr, otherwise: Expr) -> Result<Expr> {
        let yes = self.special(Special::True);
        let pairs: Vec<(Expr, Expr)> = match value.node() {
            Node::Func(Func::Piecewise, pairs) => pairs
                .iter()
                .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
                .collect(),
            _ => vec![(value.clone(), yes.clone())],
        };
        if pairs.iter().any(|(v, _)| is_integral(v)) {
            return Ok(value);
        }
        let infinite = |v: &Expr| {
            has_node(v, |n| {
                matches!(
                    n.node(),
                    Node::Special(
                        Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
                    )
                )
            })
        };
        let (mut kept, mut finite_before) = (vec![], vec![]);
        for (v, when) in pairs {
            if infinite(&v) {
                let mut when = vec![when];
                when.extend(finite_before.iter().cloned());
                kept.push((v, self.and_or(true, when)?));
            } else {
                finite_before.push(self.not(&when)?);
                kept.push((v, self.and_or(true, vec![when, cond.clone()])?));
            }
        }
        kept.push((otherwise, yes));
        Ok(self.piecewise(kept, true))
    }
    fn periodic_absolute_values(&self, f: &Expr, x: &Expr) -> Result<bool> {
        let mut found = false;
        for n in post_order(std::slice::from_ref(f)) {
            if let Node::Func(Func::Abs | Func::Sign, args) = n.node()
                && has(&args[0], x)
            {
                if !matches!(self.periodicity(&args[0], x, false)?, Some(p) if !p.is_zero()) {
                    return Ok(false);
                }
                found = true;
            }
        }
        Ok(found)
    }
    fn integrate_new_absolute_values(
        &self,
        f: &Expr,
        limits: &[Expr],
        hints: &IntegralHints,
    ) -> Result<Expr> {
        let finite_real = |b: &Expr| {
            let known = facts(b);
            known.real() == Some(true) && known.finite() == Some(true)
        };
        if !limits[1..].iter().all(finite_real) {
            return Ok(f.clone());
        }
        let mut done: ExprMap<Expr> = ExprMap::default();
        for i in post_order(std::slice::from_ref(f)) {
            if is_integral(&i)
                && i.args().len() == 2
                && i.args()[1].args() == limits
                && self.periodic_absolute_values(&i.args()[0], &limits[0])?
            {
                done.insert(i.clone(), self.integral_doit(&i, hints)?);
            }
        }
        Ok(if done.is_empty() {
            f.clone()
        } else {
            self.xreplace_one(f, &done)
        })
    }
    fn try_meijerg(
        &self,
        f: &Expr,
        l: &[Expr],
        nlimits: usize,
        conds: Conds,
    ) -> Result<Option<Expr>> {
        if l.len() != 3 {
            return Ok(None);
        }
        let (x, a, b) = (&l[0], &l[1], &l[2]);
        // A failed or uncovered Meijer reduction leaves the existing
        // antiderivative/bounds dispatch in control.
        let (r, cond) = match self.meijerint_definite_hook(f, x, a, b)? {
            Attempt::Done(r) => r,
            Attempt::Failed | Attempt::Unported => return Ok(None),
        };
        Ok(Some(match conds {
            Conds::Piecewise => {
                let u = self.integral_(f, vec![self.tuple_(l.to_vec())])?;
                self.piecewise(vec![(r, cond), (u, self.special(Special::True))], false)
            }
            Conds::Separate => {
                if nlimits != 1 {
                    return Err(value_err(
                        "conds=separate not supported in multiple integrals",
                    ));
                }
                self.tuple_(vec![r, cond])
            }
            Conds::None => r,
        }))
    }
    fn heaviside_default(&self, f: &Expr) -> Result<Expr> {
        let half = self.half();
        let mut map: ExprMap<Expr> = ExprMap::default();
        for n in post_order(std::slice::from_ref(f)) {
            if let Node::Func(Func::Heaviside, a) = n.node()
                && a[1] != half
            {
                map.insert(
                    n.clone(),
                    self.func_(Func::Heaviside, vec![a[0].clone(), half.clone()]),
                );
            }
        }
        Ok(if map.is_empty() {
            f.clone()
        } else {
            self.xreplace_one(f, &map)
        })
    }
}
