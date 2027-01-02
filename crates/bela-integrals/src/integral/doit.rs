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
use crate::build::compare::is_comparable;
use crate::build::concrete::is_sum;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::traverse::post_order;

use super::super::interval::Followed;
use super::super::methods::Attempt;
use super::super::{has, has_node, is_integral};
use super::definite::{Checked, Stage};
use super::with_floats::{self, without_content};
use super::{Conds, EvalKw, IntegralHints};
use crate::rule_based::verify::within_range;

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

fn has_func(e: &Expr, fs: &[Func]) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(f, _) if fs.contains(f)))
}

/// `f.rewrite(Piecewise)` with the deltas kept: as a function of the points,
/// `DiracDelta(u)` is 0 but for some of them, and its integral would be 0. The
/// pieces of `u` become those of the delta.
fn pieces_beside_deltas(c: &Context, f: &Expr) -> Result<Expr> {
    let rewrite = |e: &Expr| c.rewrite(e, crate::rewrite::Target::Piecewise);
    let (mut hidden, mut shown) = (ExprMap::default(), ExprMap::default());
    for n in post_order(std::slice::from_ref(f)) {
        let Node::Func(Func::DiracDelta, args) = n.node() else {
            continue;
        };
        let mut args = args.to_vec();
        args[0] = rewrite(&args[0])?;
        let name = c.dummy(Some("delta"), &[(Fact::Real, true)], None)?;
        shown.insert(name.clone(), c.func(Func::DiracDelta, &args)?);
        hidden.insert(n, name);
    }
    if hidden.is_empty() {
        return rewrite(f);
    }
    let rest = rewrite(&c.xreplace_one(f, &hidden))?;
    Ok(c.xreplace_one(&rest, &shown))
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
pub(super) fn infinite_part(value: Expr) -> Expr {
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
pub(super) fn real_where_finite(f: &Expr) -> bool {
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

/// A noninteger power whose base vanishes at zero can use different
/// principal values on the two sides. In particular, a primitive
/// verified on one side need not represent the integrand on the other.
fn power_branch_at_zero(c: &Context, e: &Expr, x: &Expr) -> Result<bool> {
    for n in post_order(std::slice::from_ref(e)) {
        if let Node::Pow([base, power]) = n.node()
            && has(base, x)
            && facts(power).integer() != Some(true)
            && facts(&c.subs1(base, x, &c.zero())?).zero() == Some(true)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The integral of `f` between numeric multiples of `s`, a parameter or an
/// expression of parameters such as `sqrt(a)`, through
/// Substitute u = log(k*x) on the positive real ray. Evaluating the
/// primitive at the endpoints alone would miss the even-order pole at u=0.
fn even_log_power_tail(c: &Context, f: &Expr, limit: &Expr) -> Result<Option<Expr>> {
    let [x, a, b] = limit.args() else {
        return Ok(None);
    };
    if *b != c.oo() {
        return Ok(None);
    }
    let factors = c.make_mul_args(f);
    for (i, factor) in factors.iter().enumerate() {
        let Node::Pow([log, power]) = factor.node() else {
            continue;
        };
        let Node::Func(Func::Log, args) = log.node() else {
            continue;
        };
        if facts(power).even() != Some(true)
            || facts(power).negative() != Some(true)
            || !power.as_number().is_some_and(|p| p.is_exact())
        {
            continue;
        }
        let Some(coeffs) = c.linear_coeffs(&args[0], std::slice::from_ref(x)) else {
            continue;
        };
        let [k, shift] = coeffs.as_slice() else {
            continue;
        };
        if !shift.is_zero() || facts(k).positive() != Some(true) || !finite_constant(k) {
            continue;
        }
        let scale = c.mul_(
            [x.clone()]
                .into_iter()
                .chain(
                    factors
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(_, f)| f.clone()),
                )
                .collect(),
        );
        if has(&scale, x)
            || !finite_constant(&scale)
            || (facts(&scale).positive() != Some(true) && facts(&scale).negative() != Some(true))
        {
            continue;
        }
        let held = c.limits_new_(Compound::Integral, f, vec![limit.clone()], 1)?;
        let real = c.relational(Compound::Equality, &c.im_(a), &c.zero())?;
        let start = c.mul_(vec![k.clone(), c.re_(a)]);
        let gt = c.relational(Compound::StrictLessThan, &c.one(), &start)?;
        let regular = c.and_or(true, vec![real.clone(), gt])?;
        let le = c.relational(Compound::LessThan, &start, &c.one())?;
        let nonnegative = c.relational(Compound::LessThan, &c.zero(), &start)?;
        let singular = c.and_or(true, vec![real, nonnegative, le])?;
        let exponent = c.add2_(power, &c.one());
        let value = c.mul_(vec![
            c.div_(&scale, &c.neg_(&exponent)),
            c.pow_(&c.func_(Func::Log, vec![start]), &exponent),
        ]);
        let infinity = if facts(&scale).positive() == Some(true) {
            c.oo()
        } else {
            c.neg_oo()
        };
        return Ok(Some(c.piecewise(
            vec![
                (value, regular),
                (infinity, singular),
                (held, c.boolean(true)),
            ],
            true,
        )));
    }
    Ok(None)
}

/// `x = s*t`: `sqrt(s**2 - x**2)` is `sqrt(s**2)*sqrt(1 - t**2)` for every `s`,
/// as the second base is positive in between. The limits of the new integral
/// are numbers, and `s` must leave its integrand.
fn by_scale(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    let ((p, u), (q, v)) = (c.as_coeff_mul_expr(a), c.as_coeff_mul_expr(b));
    let (s, p, q) = match (a.is_zero(), b.is_zero()) {
        (true, false) => (v, c.zero(), q),
        (false, true) => (u, p, c.zero()),
        (false, false) if u == v => (u, p, q),
        _ => return Ok(None),
    };
    let parameters = c.free_symbols(&s);
    let parametric = |e: &Expr| parameters.iter().any(|a| has(e, a));
    if parameters.is_empty()
        || !crate::assume::commutes(&s)
        || has(&s, x)
        || [&p, &q].iter().any(|e| facts(e).real() != Some(true))
    {
        return Ok(None);
    }
    let t = c.dummy(None, &[(Fact::Real, true)], None)?;
    let scaled = c.mul_(vec![s.clone(), t.clone()]);
    let mut roots: ExprMap<Expr> = ExprMap::default();
    for n in post_order(std::slice::from_ref(f)) {
        let Node::Pow([base, power]) = n.node() else {
            continue;
        };
        if !has(base, x) || facts(power).integer() == Some(true) || has(power, x) {
            continue;
        }
        let there = c.expand_(&c.xreplace1(&c.xreplace_one(base, &roots), x, &scaled));
        let mut outer = vec![];
        let mut inner = vec![];
        for factor in c.make_mul_args(&c.factor_terms(&there, false, false, false)) {
            if parametric(&factor) {
                outer.push(factor);
            } else {
                inner.push(factor);
            }
        }
        let (outer, inner) = (c.mul_(outer), c.mul_(inner));
        if has(&outer, &t) || !nonnegative_between(c, &inner, &t, &p, &q)? {
            return Ok(None);
        }
        let split = c.mul_(vec![c.pow_(&outer, power), c.pow_(&inner, power)]);
        roots.insert(n, split);
    }
    if roots.is_empty() {
        return Ok(None);
    }
    let g = c.xreplace1(&c.xreplace_one(f, &roots), x, &scaled);
    let (outer, inner) = c.indep_mul(&c.mul_(vec![s.clone(), g]), &t);
    if parametric(&inner) {
        return Ok(None);
    }
    let i = c.limits_new_(Compound::Integral, &inner, vec![c.tuple(&[t, p, q])?], 1)?;
    let value = if is_integral(&i) {
        c.integral_doit(&i, hints)?
    } else {
        i
    };
    // An infinite value has no direction without that of `s`.
    let done = !crate::interval::has_illegal(&value)
        && !post_order(std::slice::from_ref(&value))
            .iter()
            .any(is_integral);
    if !done {
        return Ok(None);
    }
    let lost = !parametric(&outer) && !value.is_zero() && facts(&s).zero() != Some(false);
    let value = c.mul_(vec![outer, value]);
    if !lost {
        return Ok(Some(value));
    }
    // `s` cancelled, but nothing lies between the limits where it is 0.
    let root = match s.node() {
        Node::Pow([base, power]) if facts(power).positive() == Some(true) => base,
        _ => &s,
    };
    let empty = c.relational(Compound::Equality, root, &c.zero())?;
    Ok(Some(c.piecewise(
        vec![(c.zero(), empty), (value, c.special(Special::True))],
        true,
    )))
}

/// Whether `e` is nonnegative from `p` to `q`, for a polynomial in `t` of degree 2
/// at most, or a number plus a multiple of a positive power of a nonnegative `t`.
/// The coefficients are numbers.
fn nonnegative_between(c: &Context, e: &Expr, t: &Expr, p: &Expr, q: &Expr) -> Result<bool> {
    let at = |point: &Expr| -> Result<bool> {
        Ok(facts(&c.expand_(&c.subs_(e, t, point)?)).nonnegative() == Some(true))
    };
    let (number, varying) = c.indep_add(e, t);
    let (factor, power) = c.indep_mul(&varying, t);
    if crate::assume::is_number(&number)
        && crate::assume::is_number(&factor)
        && matches!(power.node(), Node::Pow([base, exponent])
            if base == t && facts(exponent).positive() == Some(true))
        && [p, q].iter().all(|e| facts(e).nonnegative() == Some(true))
    {
        // It rises or falls all the way.
        return Ok(at(p)? && at(q)?);
    }
    let slope = crate::diff::diff(e, t)?;
    let bend = crate::diff::diff(&slope, t)?;
    if !crate::assume::is_number(&bend) {
        return Ok(false);
    }
    let ends = at(p)? && at(q)?;
    // Between two such values only a minimum can be negative.
    Ok(ends
        && (facts(&bend).nonpositive() == Some(true)
            || at(&c.neg_(&c.div_(&c.subs_(&slope, t, &c.zero())?, &bend)))?))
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

/// The work that [`known_convergence`] may take to simplify its condition.
const REFINE_WORK: u64 = 100_000;

/// Integrate an inverse square of an affine form over an exact real box.
/// The sign at every vertex certifies pole exclusion on the whole box.
fn affine_inverse_square_box(c: &Context, f: &Expr, limits: &[Expr]) -> Result<Option<Expr>> {
    let Node::Pow([base, exponent]) = f.node() else {
        return Ok(None);
    };
    let n = limits.len();
    if !(2..=6).contains(&n) || *exponent != c.int(-2) {
        return Ok(None);
    }
    let rational = |e: &Expr| {
        matches!(
            e.as_number(),
            Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))
        )
    };
    let mut vars = Vec::with_capacity(n);
    let mut ends = Vec::with_capacity(n);
    for limit in limits {
        let [var, lo, hi] = limit.args() else {
            return Ok(None);
        };
        if vars.contains(var) || !rational(lo) || !rational(hi) {
            return Ok(None);
        }
        vars.push(var.clone());
        ends.push([lo, hi]);
    }
    let Some(mut coeffs) = c.linear_coeffs(base, &vars) else {
        return Ok(None);
    };
    if !coeffs.iter().all(rational) {
        return Ok(None);
    }
    let offset = coeffs.pop().expect("affine constant coefficient");
    if coeffs.iter().any(Expr::is_zero) {
        return Ok(None);
    }
    let degree = (n - 2) as i64;
    let factorial = (1..=degree).product::<i64>();
    let scale = c.mul(std::iter::once(c.int(factorial)).chain(coeffs.iter().cloned()))?;
    let mut positive = None;
    let mut terms = Vec::with_capacity(1 << n);
    for corner in 0..(1u32 << n) {
        let mut at = offset.clone();
        for (i, [lo, hi]) in ends.iter().enumerate() {
            let value = if corner & (1 << i) == 0 { lo } else { hi };
            at = c.add2_(&at, &c.mul_(vec![coeffs[i].clone(), (*value).clone()]));
        }
        let sign = facts(&at).positive().unwrap_or(false);
        if at.is_zero() || positive.is_some_and(|first| sign != first) {
            return Ok(None);
        }
        positive = Some(sign);
        // The n-th primitive of 1/t² is -t^(n-2)*log|t|/(n-2)!
        // up to a polynomial of degree n-2, whose box difference is zero.
        let magnitude = if sign { at.clone() } else { c.neg(&at)? };
        let log = c.func(Func::Log, &[magnitude])?;
        let signed = if (n - corner.count_ones() as usize) % 2 == 0 {
            c.int(-1)
        } else {
            c.one()
        };
        let coefficient = c.div(&c.mul([signed, c.pow(&at, &c.int(degree))?])?, &scale)?;
        terms.push(c.mul([coefficient, log])?);
    }
    Ok(Some(c.add(terms)?))
}

/// Discharge an affine pole condition over a box of enclosing real limits.
/// Restrict to exact rational endpoints and coefficients; an unresolved
/// condition must still travel with the primitive.
fn known_on_outer_box(c: &Context, cond: &Expr, limits: &[Expr]) -> Result<bool> {
    fn holds(c: &Context, cond: &Expr, vars: &[Expr], ends: &[(&Expr, &Expr)]) -> bool {
        if *cond == c.boolean(true) {
            return true;
        }
        let Node::Compound(kind, args) = cond.node() else {
            return false;
        };
        let positive = |high: &Expr, low: &Expr, strict: bool| {
            let delta = c.sub_(high, low);
            let Some(mut coeffs) = c.linear_coeffs(&delta, vars) else {
                return false;
            };
            let mut min = coeffs.pop().expect("affine constant coefficient");
            for (coeff, (lo, hi)) in coeffs.iter().zip(ends) {
                let Some(n) = coeff.as_number().filter(|n| n.is_exact()) else {
                    return false;
                };
                let at = if n.is_negative() { hi } else { lo };
                min = c.add2_(&min, &c.mul_(vec![coeff.clone(), (*at).clone()]));
            }
            let fact = if strict {
                Fact::Positive
            } else {
                Fact::Nonnegative
            };
            crate::assume::ask(&min, fact) == Some(true)
        };
        match (kind, args.as_ref()) {
            (Compound::Or, terms) => terms.iter().any(|e| holds(c, e, vars, ends)),
            (Compound::And, terms) => terms.iter().all(|e| holds(c, e, vars, ends)),
            (Compound::StrictGreaterThan, [a, b]) => positive(a, b, true),
            (Compound::StrictLessThan, [a, b]) => positive(b, a, true),
            (Compound::GreaterThan, [a, b]) => positive(a, b, false),
            (Compound::LessThan, [a, b]) => positive(b, a, false),
            (Compound::Unequality, [a, b]) => positive(a, b, true) || positive(b, a, true),
            _ => false,
        }
    }

    if limits.is_empty() || limits.len() > 8 {
        return Ok(false);
    }
    let mut reps = ExprMap::default();
    let mut vars = vec![];
    let mut ends = vec![];
    for limit in limits {
        let [v, a, b] = limit.args() else {
            return Ok(false);
        };
        if reps.contains_key(v)
            || ![a, b]
                .iter()
                .all(|e| e.as_number().is_some_and(|n| n.is_exact()))
        {
            return Ok(false);
        }
        let u = c.dummy(None, &[(Fact::Real, true)], None)?;
        reps.insert(v.clone(), u.clone());
        vars.push(u);
        ends.push(if c.is_lt(b, a) == Some(true) {
            (b, a)
        } else {
            (a, b)
        });
    }
    // A real dummy simplifies re/im projections without assuming a sign
    // outside the box; the bounds above provide the sign proof.
    let refined = c.xreplace_one(cond, &reps);
    Ok(holds(c, &refined, &vars, &ends))
}

/// Determine whether a convergence condition can be discharged using the
/// declared facts and the active native assumption scope. Refinement can
/// remove `re` under a real/sign assumption before the affine proof.
fn known_convergence(c: &Context, cond: &Expr) -> Result<bool> {
    use bela_assumptions_checked::native_conditions as scope;
    if *cond == c.boolean(true) {
        return Ok(true);
    }
    // Refining a long condition can take very long.
    let refined = bela_par::work::limited(REFINE_WORK, || scope::refine(c, cond, &[]));
    let Some((refined, _)) = refined else {
        let _ = crate::build::take_pending_error();
        return Ok(false);
    };
    let refined = refined?;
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

/// [`infinite_part`] of the last piece of `value`, which is for the single
/// value of a parameter that the first piece leaves out, if the integrand `f`
/// is real for it at real `x`.
fn infinite_where_real(c: &Context, f: &Expr, x: &Expr, value: Expr) -> Expr {
    let Node::Func(Func::Piecewise, pairs) = value.node() else {
        return value;
    };
    let [first, last] = &pairs[..] else {
        return value;
    };
    // The value is left out by `Ne(a, value)`, maybe beside bounds such as
    // `a < oo`.
    let conditions = match first.args()[1].node() {
        Node::Compound(Compound::And, conditions) => &conditions[..],
        _ => &first.args()[1..],
    };
    let mut left_out = None;
    for condition in conditions {
        match condition.node() {
            Node::Compound(Compound::Unequality, sides) if left_out.is_none() => {
                left_out = Some(sides);
            }
            Node::Compound(Compound::StrictLessThan | Compound::StrictGreaterThan, sides)
                if sides.iter().any(|e| facts(e).infinite() == Some(true)) => {}
            _ => return value,
        }
    }
    let (Some(sides), Node::Special(Special::True)) = (left_out, last.args()[1].node()) else {
        return value;
    };
    let Ok(line) = c.dummy(None, &[(Fact::Real, true)], None) else {
        return value;
    };
    let real = matches!(sides[0].node(), Node::Symbol(_))
        && c.free_symbols(&sides[1]).is_empty()
        && c.subs_(f, &sides[0], &sides[1])
            .is_ok_and(|there| real_where_finite(&c.xreplace1(&there, x, &line)));
    if !real {
        return value;
    }
    let pair = |p: &Expr| (p.args()[0].clone(), p.args()[1].clone());
    let (infinite, always) = pair(last);
    c.piecewise(vec![pair(first), (infinite_part(infinite), always)], true)
}

/// The integral at the single parameter values that `cond` leaves out with
/// `Ne(a, value)`, because the general form isn't defined there: `1/(a*x + 1)`
/// at `a = 0`.
fn at_left_out_values(
    c: &Context,
    kind: Compound,
    f: &Expr,
    limit: &Expr,
    cond: &Expr,
    hints: &IntegralHints,
) -> Result<Vec<(Expr, Expr)>> {
    let mut pieces = vec![];
    for part in match cond.node() {
        Node::Compound(Compound::And, parts) => parts.to_vec(),
        _ => vec![cond.clone()],
    } {
        let Node::Compound(Compound::Unequality, sides) = part.node() else {
            continue;
        };
        let (Node::Symbol(_), true) = (sides[0].node(), c.free_symbols(&sides[1]).is_empty())
        else {
            continue;
        };
        let there = c.subs_(f, &sides[0], &sides[1])?;
        if crate::undefined(&there) || !has(&there, &limit.args()[0]) && there.is_zero() {
            continue;
        }
        let integral = c.limits_new_(kind, &there, vec![limit.clone()], 1)?;
        let value = if is_integral(&integral) {
            c.integral_doit(&integral, hints)?
        } else {
            integral
        };
        let plain = |n: &Expr| !is_integral(n) && !is_piecewise(n);
        if crate::undefined(&value) || !post_order(std::slice::from_ref(&value)).iter().all(plain) {
            continue;
        }
        let equal = c.relational(Compound::Equality, &sides[0], &sides[1])?;
        pieces.push((value, equal));
    }
    Ok(pieces)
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
                && !has(b, x)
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
        Node::Pow([base, b]) if base == x && !has(b, x) && finite && finite_parameter(c, b) => {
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
            if !p[1].is_one() || has(rate, x) || !finite_parameter(c, rate) {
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
    /// [`Self::integral_doit`] within a scope that the user can stop.
    fn integral_value(&self, e: &Expr, hints: &IntegralHints) -> Result<Expr>;
}

impl IntegralDoitContext for crate::Context {
    fn integral_doit(&self, e: &Expr, hints: &IntegralHints) -> Result<Expr> {
        if let Some((plain, back)) = bela_core::indexed::integration::without_index_parameters(e) {
            let value = self.integral_doit(&plain, hints)?;
            return Ok(self.xreplace_one(&value, &back));
        }
        crate::interrupt::stoppable(|| {
            // The methods integrate parts of the integrand in the same way, and
            // each level takes much stack.
            let value = crate::recursion::nested(|| self.integral_value(e, hints))??;
            let unbounded = |n: &Expr| {
                matches!(
                    n.node(),
                    Node::Special(
                        Special::NaN
                            | Special::Infinity
                            | Special::NegativeInfinity
                            | Special::ComplexInfinity
                    )
                )
            };
            // A primitive with a logarithm and a root can be undefined at the
            // end where both have their branch point.
            if is_integral(e)
                && [hints.manual, hints.meijerg, hints.risch, hints.heurisch]
                    .iter()
                    .all(|method| *method != Some(true))
                && hints.conds == Conds::Piecewise
                && post_order(std::slice::from_ref(&value))
                    .iter()
                    .any(unbounded)
                && let [function, limit] = e.args()
                && let [x, a, b] = limit.args()
                && has_func(function, &[Func::Log])
                && let Some(recovered) =
                    super::endpoint_germs::negative_log_root(self, function, x, a, b, hints)?
            {
                let resolved = recovered != self.nan()
                    && !post_order(std::slice::from_ref(&recovered))
                        .iter()
                        .any(is_integral);
                return Ok(if resolved { recovered } else { e.clone() });
            }
            Ok(value)
        })?
    }
    fn integral_value(&self, e: &Expr, hints: &IntegralHints) -> Result<Expr> {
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
        // A claim about `e` changes nothing here.
        let kind = match e.node() {
            Node::Compound(k, _) => k.without_claim(),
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
        if chosen == 0
            && kind == Compound::Integral
            && let Some(value) = affine_inverse_square_box(self, &args[0], limits)?
        {
            return Ok(value);
        }
        if let [lim] = limits
            && chosen == 0
        {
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
        // With an upper bound only it is an antiderivative at that point, where
        // a constant more or less doesn't matter.
        if limits.iter().any(|l| l.args().len() == 3)
            && let Some(value) = with_floats::definite(self, e, hints)
        {
            return Ok(value);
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
            // The rules write such an answer out in all of its terms.
            let kw = super::EvalKw::default_kw(h.conds);
            if decimals.is_none()
                && let Some(value) =
                    crate::long_exponential_polynomial::integrate(self, &function, x, &kw)?
            {
                return Ok(value);
            }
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
            let by_rest =
                |g: &Expr, u: &Expr| crate::integrate_part(self, g, std::slice::from_ref(u));
            if let Some(value) = crate::undefined_functions::integrate(self, &function, x, by_rest)
            {
                return Ok(value);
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
        let mut sizes = vec![];
        let mut undo: ExprMap<Expr> = reps.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
        // A negative parameter is minus a positive one. The Meijer G
        // functions' conditions on the argument of a parameter are met by
        // positive ones, and their values are wrong for some negative ones.
        if kind == Compound::Integral && limits.iter().all(|l| l.args().len() == 3) {
            let bound: Vec<&Expr> = limits.iter().map(|l| &l.args()[0]).collect();
            for s in self.free_symbols(e) {
                if !bound.contains(&&s) && facts(&s).negative() == Some(true) {
                    let p = self.dummy(None, &[(Fact::Positive, true)], None)?;
                    reps.insert(s.clone(), self.neg_(&p));
                    sizes.push(p.clone());
                    undo.insert(p, self.neg_(&s));
                }
            }
        }
        if !reps.is_empty() {
            let replaced = self.xreplace_one(e, &reps);
            let did = if is_integral(&replaced) {
                self.integral_doit(&replaced, hints)?
            } else {
                self.doit(&replaced)?
            };
            let did = if sizes.is_empty() {
                did
            } else {
                // Unevaluated: as it was, without a sign taken out.
                let bare = self.neg_(&did);
                let held = [&did, &bare].into_iter().find(|d| is_integral(d));
                if held.is_some_and(|d| {
                    d.args().len() == replaced.args().len() && d.args()[1..] == replaced.args()[1..]
                }) {
                    return Ok(e.clone());
                }
                crate::meijer::definite::turn_comparisons(self, &did, &sizes)?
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
        if kind == Compound::Integral
            && chosen == 0
            && let [limit] = limits
            && let Some(value) = even_log_power_tail(self, &function, limit)?
        {
            return Ok(value);
        }
        // Logarithms on the half line and over a quarter of a period: the
        // other methods have long forms for some of these.
        let transforms = kind == Compound::Integral && chosen == 0 && limits.len() == 1;
        let by_transforms = |stage| -> Result<Option<Expr>> {
            let [x, a, b] = limits[0].args() else {
                return Ok(None);
            };
            if !transforms || pending() {
                return Ok(None);
            }
            let Some((value, open)) =
                super::definite::integrate(self, &function, x, (a, b), stage)?
            else {
                return Ok(None);
            };
            if open.is_empty() || h.conds == Conds::None {
                return Ok(Some(value));
            }
            let open = self.and_or(true, open)?;
            if known_convergence(self, &open)? {
                return Ok(Some(value));
            }
            if h.conds == Conds::Separate {
                return Ok(Some(self.tuple_(vec![value, open])));
            }
            let held = self.limits_new_(kind, &function, limits.to_vec(), 1)?;
            Ok(Some(self.piecewise(
                vec![(value, open), (held, self.special(Special::True))],
                true,
            )))
        };
        if let Some(value) = by_transforms(Stage::First)? {
            return Ok(value);
        }
        let last = |found: Result<Expr>| -> Result<Expr> {
            let found = match found {
                Ok(e) => super::definite::plainer(self, &e),
                Err(e) => Err(e),
            };
            // A hypergeometric function that stayed is no closed form.
            let special = [Func::Hyper, Func::Meijerg];
            let unknown = match &found {
                Ok(e) => {
                    !is_piecewise(e)
                        && (has_func(e, &special) && !has_func(&function, &special)
                            || post_order(std::slice::from_ref(e)).iter().any(is_integral))
                }
                Err(e) => matches!(e, Error::Unsupported(_) | Error::NotImplemented(_)),
            };
            if !unknown {
                return found;
            }
            if found.is_err() {
                let _ = crate::build::take_pending_error();
            }
            match by_transforms(Stage::Last)? {
                Some(value) => Ok(value),
                None => found,
            }
        };
        let search = Search {
            kind,
            limits,
            h: &h,
            kw,
            hints,
            default_indefinite_search,
        };
        let value = last(by_antiderivatives(self, function.clone(), &search))?;
        if default_indefinite_search
            && limits.len() > 1
            && post_order(std::slice::from_ref(&value))
                .iter()
                .any(is_integral)
            && let Some(value) = super::reorder::integrate(self, &function, limits, hints)?
        {
            return Ok(value);
        }
        if let [limit] = limits
            && limit.args().len() == 3
            && kind == Compound::Integral
            && h.conds == Conds::Piecewise
        {
            return super::exceptional::complete(self, &function, limit, value, hints);
        }
        Ok(value)
    }
}

/// The arguments of `Integral.doit`, after its special cases.
struct Search<'a> {
    kind: Compound,
    limits: &'a [Expr],
    /// The hints with the chosen method.
    h: &'a IntegralHints,
    kw: EvalKw,
    /// The hints as given.
    hints: &'a IntegralHints,
    default_indefinite_search: bool,
}

/// What stands for the `value` of `Integral(f, limit)`, if that is wrong.
fn settled(
    c: &Context,
    f: &Expr,
    limit: &Expr,
    value: &Expr,
    search: &Search<'_>,
) -> Result<Option<Expr>> {
    if post_order(std::slice::from_ref(value))
        .iter()
        .any(|e| is_integral(e) && e.args()[0] == *f)
        && !is_piecewise(value)
        // Asked for without the conditions it needs.
        || search.h.conds == Conds::None
    {
        return Ok(None);
    }
    let unevaluated = || c.limits_new_(search.kind, f, vec![limit.clone()], 1);
    // Infinite and an integral of the rest, which may be infinite as well.
    if let Node::Add(terms) = value.node()
        && terms.iter().any(|t| {
            matches!(
                t.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            )
        })
        && post_order(terms).iter().any(is_integral)
    {
        return unevaluated().map(Some);
    }
    if let Some(right) = super::settle::beside_infinity(c, f, limit, value, search.hints)? {
        return right.map_or_else(unevaluated, Ok).map(Some);
    }
    if !super::settle::is_wrong(c, f, limit, value)? {
        return Ok(None);
    }
    if search.default_indefinite_search
        && let Some(value) = super::settle::again(c, f, limit, search.hints)?
    {
        return Ok(Some(value));
    }
    unevaluated().map(Some)
}

/// The integrations in turn, each by an antiderivative or the Meijer G
/// function.
fn by_antiderivatives(c: &Context, function: Expr, search: &Search<'_>) -> Result<Expr> {
    let Search {
        kind,
        limits,
        h,
        kw,
        hints,
        default_indefinite_search,
    } = *search;
    let mut function = function;
    let mut undone: Vec<Expr> = vec![];
    let mut ulj = ExprSet::default();
    // The integrand and the limit of the step before, to check its value.
    let mut step: Option<(Expr, &Expr)> = None;
    for (index, xab) in limits.iter().map(Some).chain([None]).enumerate() {
        if let Some((f, limit)) = step.take()
            && let Some(settled) = settled(c, &f, limit, &function, search)?
        {
            if is_integral(&settled) {
                undone.push(limit.clone());
            }
            function = settled;
        }
        let Some(xab) = xab else {
            break;
        };
        if kind == Compound::Integral && xab.args().len() == 3 {
            step = Some((function.clone(), xab));
        }
        let l = xab.args();
        let x = &l[0];
        let uli: ExprSet = match l.len() {
            1 => [x.clone()].into_iter().collect(),
            2 => c.free_symbols(&l[1]),
            _ => {
                let mut s = c.free_symbols(&l[1]);
                s.extend(c.free_symbols(&l[2]));
                s
            }
        };
        if ulj.contains(x) || undone.iter().any(|v| uli.contains(&v.args()[0])) {
            undone.push(xab.clone());
            ulj.extend(uli);
            function = c.limits_new_(kind, &function, vec![xab.clone()], 1)?;
            if let Some(factored) = without_content(c, &function)?
                && !is_integral(&factored)
            {
                function = factored;
            }
            continue;
        }
        if kind == Compound::Integral
            && default_indefinite_search
            && let [_, a, b] = l
            && let Some(value) = super::definite::removable_exponential(c, &function, x, a, b)?
        {
            function = value;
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
            let xr = c.dummy(Some("xr"), &[(Fact::Real, true)], None)?;
            let f = c.xreplace1(&function, x, &xr);
            let f = pieces_beside_deltas(c, &f)?;
            function = c.xreplace1(&f, &xr, x);
        } else if l.len() == 3
            && has_func(&function, &[Func::Heaviside])
            && !has_func(&function, &[Func::DiracDelta])
            && l[1..]
                .iter()
                .all(|b| real_ext(b) && facts(b).infinite() != Some(true))
        {
            let xr = c.dummy(Some("xr"), &[(Fact::Real, true)], None)?;
            let f = c.xreplace1(&function, x, &xr);
            let steps = post_order(std::slice::from_ref(&f));
            if steps
                .iter()
                .all(|n| !matches!(n.node(), Node::Func(Func::Heaviside, u) if !real_ext(&u[0])))
            {
                let f = c.rewrite(&f, crate::rewrite::Target::Piecewise)?;
                function = c.xreplace1(&f, &xr, x);
            }
        } else if has_func(&function, &[Func::Min, Func::Max]) {
            function = pieces_beside_deltas(c, &function)?;
        }
        if has_func(&function, &[Func::Piecewise]) && !is_piecewise(&function) {
            function = c.piecewise_fold(&function, None)?;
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
                crate::trig_substitution::integrate(c, &c.mul(dependent)?, x)?
            {
                function = c.mul(
                    independent
                        .into_iter()
                        .chain([primitive])
                        .collect::<Vec<_>>(),
                )?;
                continue;
            }
        }
        // The antiderivative of a root of a sum depends on the sign of the scale.
        let mut scale_tried = false;
        if default_indefinite_search
            && let [_, a, b] = l
            && [a, b].iter().any(|e| facts(e).nonnegative() != Some(true))
            && post_order(std::slice::from_ref(&function)).iter().any(|n| {
                matches!(n.node(), Node::Pow([base, power])
                    if matches!(base.node(), Node::Add(_))
                        && has(base, x)
                        && crate::assume::is_number(power)
                        && facts(power).integer() == Some(false))
            })
            && {
                scale_tried = true;
                true
            }
            && let Some(value) = by_scale(c, &function, x, a, b, hints)?
        {
            function = value;
            continue;
        }
        let eval_primitive = |f: &Expr| {
            let conditional = crate::meijer::conditional_count();
            let declined = crate::meijer::declined_count();
            match c.eval_integral(f, x, &kw) {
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
                        && let Some(answer) = c.meijer_repair_binomial_phase(f, x)?
                    {
                        return Ok(Some(answer));
                    }
                    c.meijer_repair_binomial_resonance(f, x)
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
        let range = match l {
            [x, a, b] => Some([x.clone(), a.clone(), b.clone()]),
            // Perhaps for a definite one.
            _ => crate::rule_based::verify::range(),
        };
        let eval_primitive = |f: &Expr| {
            within_range(range.clone(), || {
                with_floats::antiderivative(c, f, x, eval_primitive)
            })
        };
        let mut antideriv: Option<Expr>;
        if is_piecewise(&function) {
            antideriv = if l.len() == 1 {
                Some(c.piecewise_eval_integral(&function, x, &kw)?)
            } else {
                let on_interval = match l {
                    [_, a, b] => c.pw_restrict_periodic(&function, x, a, b)?,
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
                    .any(|b| has(b, &c.oo()) || has(b, &c.neg_oo())))
            {
                if let Some(r) = c.try_meijerg(&function, l, limits.len(), h.conds)? {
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
                    if let Some(r) = c.try_meijerg(&function, l, limits.len(), h.conds)? {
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
            if l.len() == 3 && super::settle::jumps_on_real_line(c, a, x, &l[1..])? {
                // As in SymPy, the value for real ends, without that condition.
                function = match super::settle::for_real_ends(c, &function, xab, hints)? {
                    Some(value) => value,
                    None => {
                        undone.push(xab.clone());
                        c.limits_new_(kind, &function, vec![xab.clone()], 1)?
                    }
                };
                continue;
            }
            antideriv = Some(c.atan_tan_continuity(a, x)?);
        }
        let Some(antideriv) = antideriv else {
            let i = c.limits_new_(kind, &function, vec![xab.clone()], 1)?;
            let held = without_content(c, &i)?.unwrap_or(i);
            if default_indefinite_search
                && !scale_tried
                && let [_, a, b] = l
                && let Some(value) = by_scale(c, &function, x, a, b, hints)?
            {
                function = value;
                continue;
            }
            if l.len() == 3 && !has_func(&function, &[Func::Abs, Func::Sign]) {
                let done = c.integrate_new_absolute_values(&held, l, hints)?;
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
            if let Some(factored) = without_content(c, &function)?
                && !is_integral(&factored)
            {
                function = factored;
            }
            continue;
        };
        if l.len() == 1 {
            function = c.meijer_guard_indefinite_binomial(&function, x, antideriv)?;
            continue;
        }
        let (mut a, mut b) = if l.len() == 3 {
            (Some(l[1].clone()), l[2].clone())
        } else {
            (None, l[1].clone())
        };
        if h.deep {
            a = a.map(|a| c.doit(&a)).transpose()?;
            b = c.doit(&b)?;
        }
        if let Some(a) = &a
            && let zero = c.zero()
            && (c.is_lt(a, &zero) == Some(true) && c.is_lt(&zero, &b) == Some(true)
                || c.is_lt(&b, &zero) == Some(true) && c.is_lt(&zero, a) == Some(true))
        {
            let power_branch =
                power_branch_at_zero(c, &function, x)? || power_branch_at_zero(c, &antideriv, x)?;
            if power_branch || differs_across_zero(&function, &antideriv, x) {
                let mut sides = vec![];
                for (p, q) in [(a, &zero), (&zero, &b)] {
                    let limits = c.tuple(&[x.clone(), p.clone(), q.clone()])?;
                    // A new variable, so that its sign can be assumed.
                    let t = c.dummy(None, &[], None)?;
                    let side = c.limits_new_(kind, &function, vec![limits], 1)?;
                    let side = c.xreplace1(&side, x, &t);
                    sides.push(if is_integral(&side) {
                        c.integral_doit(&side, hints)?
                    } else {
                        side
                    });
                }
                if !post_order(&sides).iter().any(is_integral) {
                    function = if real_where_finite(&function) {
                        infinite_part(c.add_(sides))
                    } else {
                        let sides = sides.into_iter();
                        c.add_(
                            sides
                                .map(|side| infinite_where_real(c, &function, x, side))
                                .collect(),
                        )
                    };
                    continue;
                }
                if power_branch {
                    // Do not fall through to a primitive on an unproved
                    // common branch when either half could not be done.
                    undone.push(xab.clone());
                    function = c.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                    continue;
                }
            }
        }
        if let Some(a) = &a
            && crate::build::compare::is_comparable(a)
            && crate::build::compare::is_comparable(&b)
            && super::binomial::leaves_disk(c, &antideriv, x, a, &b)?
        {
            if let Some(value) = super::binomial::definite(c, &function, x, a, &b)? {
                function = value;
            } else {
                undone.push(xab.clone());
                function = c.limits_new_(kind, &function, vec![xab.clone()], 1)?;
            }
            continue;
        }
        let ends: Vec<&Expr> = a.iter().chain([&b]).collect();
        let evaluated = c
            .eval_antiderivative(&function, &antideriv, x, a.as_ref(), &b)
            .and_then(|(value, cond)| {
                if has_func(&antideriv, &[Func::Piecewise]) {
                    let mut conds = vec![];
                    for at in ends {
                        conds.extend(c.integrable_at(&function, x, at)?);
                    }
                    let value = if cond.is_some() || conds.is_empty() {
                        value
                    } else {
                        let u = c.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                        c.where_integrable(value, c.and_or(true, conds)?, u)?
                    };
                    return Ok((value, cond));
                }
                let mut conds: Vec<Expr> = cond.into_iter().collect();
                for at in ends {
                    conds.extend(c.integrable_at(&function, x, at)?);
                }
                Ok(if conds.is_empty() {
                    (value, None)
                } else {
                    (value, Some(c.and_or(true, conds)?))
                })
            });
        let evaluated = evaluated.map(|(value, cond)| {
            let on_line = ends_real(a.as_ref(), &b) && real_where_finite(&function);
            let value = if on_line {
                infinite_part(value)
            } else if ends_real(a.as_ref(), &b) {
                infinite_where_real(c, &function, x, value)
            } else {
                value
            };
            (value, cond)
        });
        let evaluated = evaluated.and_then(|(mut value, cond)| {
            if cond.is_none()
                && let Some(a) = &a
                && ends_real(Some(a), &b)
                && let Some(separated) =
                    super::endpoint_germs::missing_divergence(c, &antideriv, x, a, &b, &value)?
            {
                value = separated;
            }
            Ok((value, cond))
        });
        match evaluated {
            Ok((f, None)) => {
                function = if l.len() == 3 && !has_func(&function, &[Func::Abs, Func::Sign]) {
                    c.integrate_new_absolute_values(&f, l, hints)?
                } else {
                    f
                };
            }
            // Right only while parameter-dependent singularities stay
            // outside the interval: otherwise the integral unevaluated.
            Ok((f, Some(cond))) => {
                function = if h.conds == Conds::None
                    || known_convergence(c, &cond)?
                    || known_on_outer_box(c, &cond, &limits[index + 1..])?
                {
                    f
                } else if h.conds == Conds::Separate && limits.len() == 1 {
                    c.tuple_(vec![f, cond])
                } else {
                    let mut pieces = vec![(f, cond.clone())];
                    pieces.extend(at_left_out_values(c, kind, &function, xab, &cond, hints)?);
                    let u = c.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                    pieces.push((u, c.special(Special::True)));
                    c.piecewise(pieces, true)
                };
            }
            // SymPy's `NotImplementedError` (which bela's limits report as
            // `Unsupported`): the integral stays unevaluated.
            Err(Error::NotImplemented(_) | Error::Unsupported(_)) => {
                if default_indefinite_search
                    && !scale_tried
                    && let [_, a, b] = l
                    && let Some(value) = by_scale(c, &function, x, a, b, hints)?
                {
                    function = value;
                    continue;
                }
                undone.push(xab.clone());
                function = c.limits_new_(kind, &function, vec![xab.clone()], 1)?;
                if let Some(factored) = without_content(c, &function)?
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
        if let Some(a) = a
            && is_comparable(a)
            && is_comparable(b)
            && self.free_symbols(integrand).len() == 1
        {
            use super::poles::{Poles, has_high_degree, hides_poles, poles_between};
            let hidden = hides_poles(anti);
            if hidden || has_high_degree(self, integrand, x) {
                match poles_between(self, integrand, x, a, b)? {
                    Poles::Odd => return Ok((self.nan(), None)),
                    Poles::Other | Poles::Undecided if hidden => {
                        return Err(Error::NotImplemented(
                            "could not integrate up to a pole of the integrand".into(),
                        ));
                    }
                    _ => {}
                }
            }
        }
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
        // What the evaluated terms alone are an antiderivative of: the rest of
        // an integration by parts keeps its own integral. `None` if an
        // integral has a factor that depends on `x`.
        let evaluated_part = integrals
            .iter()
            .map(|f| {
                let factors = self.make_mul_args(f);
                let (kept, constant): (Vec<_>, Vec<_>) = factors.into_iter().partition(is_indef);
                let [kept] = &kept[..] else {
                    return None;
                };
                (kept.args().len() == 2 && constant.iter().all(|g| !has(g, x))).then(|| {
                    self.mul_(
                        constant
                            .into_iter()
                            .chain([kept.args()[0].clone()])
                            .collect(),
                    )
                })
            })
            .collect::<Option<Vec<_>>>()
            .map(|kept| {
                if kept.is_empty() {
                    integrand.clone()
                } else {
                    self.sub_(integrand, &self.add_(kept))
                }
            });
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
                // A jump of `others` counts also where an integral is left.
                let followed = match (a, &evaluated_part) {
                    (Some(a), Some(part)) if pws.is_empty() => {
                        self.eval_followed(part, &others, x, a, b)?
                    }
                    _ => Followed::Real,
                };
                match followed {
                    Followed::Value(value) => (value, None),
                    unfollowed => {
                        let mut placed = a.map_or_else(Vec::new, |a| {
                            super::pole_free::pole_free(self, integrand, x, a, b)
                        });
                        // An integral that is left has its poles itself.
                        placed.retain(|pole| !has_node(&uneval, |e| *e == pole.factor));
                        let found =
                            self.expr_eval_interval_cond(&others, x, a, Some(b), &placed)?;
                        let wrong = a.is_some_and(|a| {
                            let part = evaluated_part.as_ref().unwrap_or(integrand);
                            let check =
                                || super::definite::compare(self, part, x, (a, b), &found.0);
                            match unfollowed {
                                Followed::Unknown => check() == Checked::Refuted,
                                Followed::Crossing => {
                                    !matches!(check(), Checked::Confirmed | Checked::NotNumeric)
                                }
                                _ => false,
                            }
                        });
                        // A value with an integral left can't be checked as a
                        // whole for values of its parameters.
                        let wrong = wrong
                            || match (a, &evaluated_part) {
                                (Some(a), Some(part))
                                    if !uneval.is_zero()
                                        && found.1.is_none()
                                        && !matches!(unfollowed, Followed::Real) =>
                                {
                                    use super::definite::check::{Verdict, verdict};
                                    // With `I`, whether the cut is crossed
                                    // depends on the size of a parameter.
                                    let turns = matches!(unfollowed, Followed::Crossing)
                                        && has_node(integrand, |e| {
                                            matches!(
                                                e.node(),
                                                Node::Special(Special::ImaginaryUnit)
                                            )
                                        })
                                        && self.free_symbols(part).iter().any(|s| s != x);
                                    turns
                                        || verdict(self, part, x, (a, b), &found.0)?
                                            == Verdict::Wrong
                                }
                                _ => false,
                            };
                        if wrong {
                            return Err(Error::NotImplemented(
                                "the antiderivative crosses a branch cut".into(),
                            ));
                        }
                        found
                    }
                }
            }
        };
        // The pieces of a Piecewise are evaluated without conditions.
        let mut conds: Vec<Expr> = cond.into_iter().collect();
        if let Some(a) = a
            && !(is_comparable(a) && is_comparable(b))
        {
            for pw in pws.iter().filter(|pw| is_piecewise(pw)) {
                for pair in pw.args() {
                    conds.extend(self.symbolic_crossings(&pair.args()[0], x, a, b)?.1);
                }
            }
        }
        let cond = if conds.is_empty() {
            None
        } else {
            Some(self.and_or(true, conds)?)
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
            let value = match self.subs_(&t, x, at) {
                // A condition such as `x <= 1/x` says nothing at 0.
                Err(Error::Type(_)) if has_func(&t, &[Func::Piecewise]) => {
                    let _ = crate::build::take_pending_error();
                    return Ok(None);
                }
                value => value?,
            };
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
