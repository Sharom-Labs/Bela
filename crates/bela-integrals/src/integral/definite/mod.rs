//! Definite integrals by integral transforms, for integrands whose
//! antiderivatives aren't known or are of no use.
//!
//! [`integrate`] brings the range to the positive half line or to a quarter of
//! a period, where [`mellin`], [`beta`], and [`exponentials`] have general
//! formulas, uses the symmetry of the range ([`reflection`]), and else takes
//! one-sided limits of an antiderivative found by rules. How a value was
//! found is not taken for a proof: it has to agree with a [`quadrature`] of the
//! integrand over the range, for several values of the parameters. A formula
//! for the wrong branch, a jump of the antiderivative inside of the range, and
//! a divergent integral all fail that.
mod beta;
pub(crate) mod check;
mod exponentials;
mod mellin;
mod narrow;
mod owen;
pub(super) mod quadrature;
mod reflection;

#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, Zero};

use crate::assume::{Fact, facts};
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::has;
use crate::hash::ExprMap;
use crate::traverse::post_order;

use mellin::Found;

/// The work for the formulas, and for an antiderivative with its limits.
const FORMULAS: u64 = 300_000;
const PRIMITIVE: u64 = 1_000_000;
/// The largest integrand.
const NODES: usize = 150;

pub(super) const HYPERBOLIC: &[Func] = &[
    Func::Sinh,
    Func::Cosh,
    Func::Tanh,
    Func::Coth,
    Func::Sech,
    Func::Csch,
];
pub(super) const TRIGONOMETRIC: &[Func] = &[
    Func::Sin,
    Func::Cos,
    Func::Tan,
    Func::Cot,
    Func::Sec,
    Func::Csc,
];

/// Which integrands to look at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Before the other methods: those with a logarithm, a power of a
    /// trigonometric function that is no integer, or a function of a
    /// trigonometric function, for which the others give long forms or none,
    /// and only by the formulas.
    First,
    /// Those the others left.
    Last,
}

/// The principal logarithm of `positive * exp(slope*x + offset)`.
/// The squared wrapped phase is continuous at a wrap, and its derivative
/// off the wraps is twice the wrapped phase times the imaginary slope.
pub(super) fn affine_log_phase(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Option<Expr>> {
    let Node::Func(Func::Log, args) = f.node() else {
        return Ok(None);
    };
    let (scale, dependent) = c.indep_mul(&args[0], x);
    let Node::Func(Func::Exp, exponent) = dependent.node() else {
        return Ok(None);
    };
    if facts(&scale).positive() != Some(true) || facts(&scale).finite() != Some(true) {
        return Ok(None);
    }
    let Some(line) = c.linear_coeffs(&c.expand_(&exponent[0]), std::slice::from_ref(x)) else {
        return Ok(None);
    };
    let (slope, offset) = (&line[0], &line[1]);
    if [a, b, slope, offset]
        .iter()
        .any(|v| facts(v).finite() != Some(true))
    {
        return Ok(None);
    }
    let rate = c.im_(slope);
    let phase = c.im_(offset);
    let pi = c.special(Special::Pi);
    let two = c.int(2);
    let period = c.m2(&two, &pi);
    let width = c.sub_(b, a);
    let midpoint = c.div_(&c.add2_(a, b), &two);
    let real = c.mul_(vec![
        width.clone(),
        c.add_(vec![
            c.sf1(Func::Log, &scale),
            c.re_(offset),
            c.m2(&c.re_(slope), &midpoint),
        ]),
    ]);
    let wrap = |phase: &Expr| {
        let turns = c.sf1(Func::Floor, &c.div_(&c.add2_(phase, &pi), &period));
        c.sub_(phase, &c.m2(&period, &turns))
    };
    let fixed = || {
        // At the cut itself the principal value is +pi, not -pi.
        let turns = c.sf1(Func::Ceiling, &c.div_(&c.sub_(&phase, &pi), &period));
        c.m2(&width, &c.sub_(&phase, &c.m2(&period, &turns)))
    };
    let turning = || {
        let squared = |end: &Expr| c.pow_(&wrap(&c.add2_(&phase, &c.m2(&rate, end))), &two);
        c.div_(&c.sub_(&squared(b), &squared(a)), &c.m2(&two, &rate))
    };
    let value = |imaginary: Expr| c.add2_(&real, &c.m2(&c.imaginary_unit(), &imaginary));
    Ok(Some(match facts(&rate).zero() {
        Some(true) => value(fixed()),
        Some(false) => value(turning()),
        None => {
            let still = c.relational(crate::Compound::Equality, &rate, &c.zero())?;
            c.piecewise(
                vec![(value(fixed()), still), (value(turning()), c.boolean(true))],
                true,
            )
        }
    }))
}

/// The removable exponential quotient `A*(exp(k*x) - 1)/x` on a
/// finite real interval. Using the real Ei and log together keeps the
/// same constant of integration on both sides of the removable point. For a
/// rate `k` that may be complex, `Chi(z) + Shi(z) - log(z)` is the entire
/// function that `Ei(z) - log(z)` is not on the negative axis.
pub(super) fn removable_exponential(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Option<Expr>> {
    if ![a, b].iter().all(|end| facts(end).real() == Some(true))
        || !post_order(std::slice::from_ref(f))
            .iter()
            .any(|e| matches!(e.node(), Node::Func(Func::Exp, _)))
    {
        return Ok(None);
    }
    let numerator = c.expand_(&c.m2(x, f));
    let Node::Add(terms) = numerator.node() else {
        return Ok(None);
    };
    let [u, v] = terms.as_ref() else {
        return Ok(None);
    };
    let (constant, moving) = if !has(u, x) {
        (u, v)
    } else if !has(v, x) {
        (v, u)
    } else {
        return Ok(None);
    };
    let (scale, kernel) = c.indep_mul(moving, x);
    if !c.add2_(constant, &scale).is_zero() || facts(&scale).finite() != Some(true) {
        return Ok(None);
    }
    let Node::Func(Func::Exp, arg) = kernel.node() else {
        return Ok(None);
    };
    let Some(line) = c.linear_coeffs(&arg[0], std::slice::from_ref(x)) else {
        return Ok(None);
    };
    if !line[1].is_zero()
        || facts(&line[0]).zero() == Some(true)
        || facts(&line[0]).finite() == Some(false)
    {
        return Ok(None);
    }
    let real_rate = facts(&line[0]).real() == Some(true);
    let at = |end: &Expr| -> Result<Expr> {
        let z = c.m2(&line[0], end);
        let gamma = c.special(Special::EulerGamma);
        let value = if real_rate {
            let absolute = c.sf1(Func::Abs, &z);
            c.sub_(&c.sf1(Func::Ei, &z), &c.sf1(Func::Log, &absolute))
        } else {
            let both = c.add2_(&c.sf1(Func::Chi, &z), &c.sf1(Func::Shi, &z));
            c.sub_(&both, &c.sf1(Func::Log, &z))
        };
        if facts(&z).zero() == Some(true) {
            Ok(gamma)
        } else if facts(&z).zero() == Some(false) {
            Ok(value)
        } else {
            let at_zero = c.relational(crate::Compound::Equality, &z, &c.zero())?;
            Ok(c.piecewise(vec![(gamma, at_zero), (value, c.boolean(true))], true))
        }
    };
    let value = c.m2(&scale, &c.sub_(&at(b)?, &at(a)?));
    if has_func(&value, &[Func::Piecewise]) {
        return c.piecewise_fold(&value, None).map(Some);
    }
    Ok(Some(value))
}

/// `Integral(f, (x, a, b))` and what must hold for it to converge, as far as
/// that isn't known.
pub(crate) fn integrate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    stage: Stage,
) -> Result<Option<(Expr, Vec<Expr>)>> {
    let early = |e: &Expr| match e.node() {
        Node::Func(Func::Log, u) => has(&u[0], x),
        Node::Func(_, u) => u.iter().any(|u| {
            let trigonometric = |n: &Expr| {
                matches!(n.node(), Node::Func(g, _) if TRIGONOMETRIC.contains(g)) && has(n, x)
            };
            post_order(std::slice::from_ref(u))
                .iter()
                .any(trigonometric)
        }),
        Node::Pow([base, p]) => {
            facts(p).integer() != Some(true)
                && has(base, x)
                && matches!(base.node(), Node::Func(g, _) if TRIGONOMETRIC.contains(g))
        }
        _ => false,
    };
    if a == b
        || !crate::rule_based::understood(f, NODES)
        || facts(a).extended_real() != Some(true)
        || facts(b).extended_real() != Some(true)
        || stage == Stage::First && !post_order(std::slice::from_ref(f)).iter().any(early)
        || bela_mp::mpf::error_maybe_pending()
    {
        return Ok(None);
    }
    if let Some(value) = affine_log_phase(c, f, x, a, b)? {
        return Ok(Some((value, vec![])));
    }
    let (found, stopped) = crate::interrupt::with_host_error(|| {
        let found = crate::rule_based::within(FORMULAS, || -> Result<Option<Found>> {
            let methods = [
                by_transform,
                by_exponential,
                beta::integrate,
                exponentials::integrate,
                reflection::integrate,
            ];
            // The last one integrates again, by all methods.
            let used = methods.len() - usize::from(stage == Stage::First);
            for method in &methods[..used] {
                let found = settled(method(c, f, x, a, b))?;
                if let Some(found) = found
                    && confirmed(c, f, x, (a, b), &found)
                {
                    return Ok(Some(found));
                }
            }
            Ok(None)
        });
        if let Some(Ok(Some(found))) = found {
            return Ok(Some(found));
        }
        if stage == Stage::First {
            return Ok(None);
        }
        crate::rule_based::within(PRIMITIVE, || by_primitive(c, f, x, a, b)).unwrap_or(Ok(None))
    });
    if let Some(e) = stopped {
        let _ = crate::build::take_pending_error();
        return Err(e);
    }
    let Some(found) = settled(found)? else {
        return Ok(None);
    };
    Ok(Some((tidy(c, f, &found.value), found.conditions)))
}

/// The value of a real integral without the imaginary unit, where it cancels.
fn tidy(c: &Context, f: &Expr, value: &Expr) -> Expr {
    let i = c.imaginary_unit();
    if !has(value, &i) || has(f, &i) {
        return value.clone();
    }
    let expanded = c.expand_(value);
    let failed = crate::build::take_pending_error().is_some();
    if failed || has(&expanded, &i) {
        value.clone()
    } else {
        expanded
    }
}

/// What a quadrature says about a value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Checked {
    Confirmed,
    Refuted,
    /// The quadrature or the value has no digits to compare.
    Undecided,
    /// A parameter, or an infinite value.
    NotNumeric,
}

/// Compare `value` with a quadrature of `f` over the range.
pub(crate) fn compare(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    value: &Expr,
) -> Checked {
    if c.free_symbols(f).iter().any(|s| s != x)
        || !crate::assume::is_number(a)
        || !crate::assume::is_number(b)
        || a == b
        || illegal(value)
    {
        return Checked::NotNumeric;
    }
    if bela_mp::mpf::error_maybe_pending() {
        return Checked::Undecided;
    }
    let (low, high, back) = if c.is_lt(b, a) == Some(true) {
        (b, a, true)
    } else {
        (a, b, false)
    };
    use crate::integration::Singular;
    let points = match crate::integration::singular_points(c, f, x, [low, high]) {
        Singular::Divergent => return Checked::Refuted,
        Singular::Points(points, _) => points,
    };
    let integral = quadrature::split_integral(c, f, x, low, high, &points);
    let _ = crate::build::take_pending_error();
    let (Some((integral, size)), Some(z)) = (integral, number(c, value)) else {
        return Checked::Undecided;
    };
    let integral = if back { -integral } else { integral };
    if quadrature::agrees(z, (integral, size)) {
        Checked::Confirmed
    } else {
        Checked::Refuted
    }
}

/// The value of a definite integral by the other methods in a plainer form.
pub(crate) fn plainer(c: &Context, e: &Expr) -> Result<Expr> {
    with_exponentials(c, &without_polar_arguments(c, e)?)
}

/// The plain number for the product `r*exp_polar(I*t)` with a positive number
/// `r` and a rational multiple `t` of `pi`, positive and less than a full turn.
/// On the way out from zero at such an angle there is no cut of a
/// polylogarithm. A full turn is on the cut, and a sum doesn't turn as a whole.
fn within_a_turn(c: &Context, z: &Expr) -> Result<Option<Expr>> {
    let factors = match z.node() {
        Node::Mul(factors) => factors.to_vec(),
        _ => vec![z.clone()],
    };
    let polar = |n: &Expr| matches!(n.node(), Node::Func(Func::ExpPolar | Func::PolarLift, _));
    let (turns, rest): (Vec<_>, Vec<_>) = factors
        .into_iter()
        .partition(|f| matches!(f.node(), Node::Func(Func::ExpPolar, _)));
    let [turn] = &turns[..] else {
        return Ok(None);
    };
    if post_order(&rest).iter().any(polar) {
        return Ok(None);
    }
    let angle = &turn.args()[0];
    let half_turn = c.mul([c.pi(), c.special(Special::ImaginaryUnit)])?;
    let half_turns = c.div_(angle, &half_turn);
    let Some(half_turns) = half_turns.as_number().and_then(|n| n.to_big_rational()) else {
        return Ok(None);
    };
    if !half_turns.is_positive() || half_turns >= BigRational::from_integer(2.into()) {
        return Ok(None);
    }
    let r = c.mul(rest)?;
    if !c.free_symbols(&r).is_empty() || facts(&r).positive() != Some(true) {
        return Ok(None);
    }
    Ok(Some(c.m2(&r, &c.exp_(angle)?)))
}

/// `e` without polar numbers in the inverse functions, which have only their
/// principal value: a polar argument says nothing more to them than the number
/// itself. The polylogarithm has more values, but only the principal one on a
/// ray from zero beside its cut.
fn without_polar_arguments(c: &Context, e: &Expr) -> Result<Expr> {
    use Func::{Acos, Acosh, Asin, Asinh, Atan, Atanh};
    let mut map: ExprMap<Expr> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        if let Node::Func(g @ (Asin | Acos | Atan | Asinh | Acosh | Atanh), u) = n.node() {
            let plain = c.unpolarify(&u[0], false)?;
            if plain != u[0] {
                let value = c.func(*g, &[plain])?;
                map.insert(n, value);
            }
        } else if let Node::Func(Func::Polylog, u) = n.node()
            && let Some(plain) = within_a_turn(c, &u[1])?
        {
            let value = c.func(Func::Polylog, &[u[0].clone(), plain])?;
            map.insert(n, value);
        }
    }
    Ok(if map.is_empty() {
        e.clone()
    } else {
        c.xreplace_one(e, &map)
    })
}

/// `e` with `exp(u)` for the hyperbolic functions of `u`, where both the sine
/// and the cosine occur and that is shorter.
fn with_exponentials(c: &Context, e: &Expr) -> Result<Expr> {
    if let Node::Func(Func::Piecewise, _) = e.node() {
        let mut map: ExprMap<Expr> = ExprMap::default();
        for branch in e.args() {
            if let Some(value) = branch.args().first() {
                map.insert(value.clone(), with_exponentials(c, value)?);
            }
        }
        map.retain(|a, b| a != b);
        return Ok(if map.is_empty() {
            e.clone()
        } else {
            c.xreplace_one(e, &map)
        });
    }
    let nodes = post_order(std::slice::from_ref(e));
    let both = nodes.iter().any(|n| match n.node() {
        Node::Func(Func::Sinh, u) => has(e, &c.func_(Func::Cosh, vec![u[0].clone()])),
        _ => false,
    });
    if !both || illegal(e) {
        return Ok(e.clone());
    }
    // Only these two: other powers stay as they are.
    let mut map: ExprMap<Expr> = ExprMap::default();
    for n in nodes {
        if let Node::Func(Func::Sinh | Func::Cosh, _) = n.node() {
            let exponentials = c.rewrite(&n, crate::rewrite::Target::Exp)?;
            map.insert(n, exponentials);
        }
    }
    let shorter = settled(Ok(Some(c.expand_(&c.xreplace_one(e, &map)))))?;
    Ok(shorter
        .filter(|s| c.count_ops(s) < c.count_ops(e))
        .unwrap_or_else(|| e.clone()))
}

/// An error while a method is tried says nothing about the integral.
fn settled<T>(found: Result<Option<T>>) -> Result<Option<T>> {
    let failed = crate::build::take_pending_error().is_some();
    crate::interrupt::check_work()?;
    Ok(found.ok().flatten().filter(|_| !failed))
}

fn is_infinite(c: &Context, e: &Expr) -> (bool, bool) {
    (
        *e == c.special(Special::NegativeInfinity),
        *e == c.special(Special::Infinity),
    )
}

/// A range with an infinite end, moved to the positive numbers.
fn by_transform(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Option<Found>> {
    let t = c.dummy(Some("t"), &[(Fact::Positive, true)], None)?;
    let moved = |to: Expr| c.subs_(f, x, &to);
    let backwards = c.neg_(&t);
    match (is_infinite(c, a).0, is_infinite(c, b).1) {
        (true, true) => {
            // y = exp(x), and for the others both halves in one.
            if has_exponential(f, x) || has_func(f, HYPERBOLIC) {
                let log = c.func_(Func::Log, vec![t.clone()]);
                let f = if has_func(f, HYPERBOLIC) {
                    c.rewrite(f, crate::rewrite::Target::Exp)?
                } else {
                    f.clone()
                };
                let g = c.div_(&c.subs_(&f, x, &log)?, &t);
                if let Some(found) = mellin::half_line(
                    c,
                    &c.powsimp(&g, true, crate::build::power_options::Combine::All, false),
                    &t,
                )? {
                    return Ok(Some(found));
                }
            }
            let (right, left) = (moved(t.clone())?, moved(backwards)?);
            mellin::half_line(c, &c.add_(vec![right, left]), &t)
        }
        (false, true) => {
            let found = mellin::half_line(c, &moved(c.add_(vec![a.clone(), t.clone()]))?, &t)?;
            if found.is_some() || a.is_zero() {
                return Ok(found);
            }
            if facts(a).positive() != Some(true) {
                return Ok(None);
            }
            // x = a*exp(t)
            let there = c.mul_(vec![a.clone(), c.exp_(&t)?]);
            let g = c.mul_(vec![moved(there.clone())?, there]);
            mellin::half_line(c, &c.expand_log_(&g), &t)
        }
        (true, false) => mellin::half_line(c, &moved(c.add_(vec![b.clone(), backwards]))?, &t),
        (false, false) => Ok(None),
    }
}

fn has_exponential(f: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(f)).iter().any(|e| {
        matches!(e.node(), Node::Func(Func::Exp, a) if has(&a[0], x))
            || matches!(e.node(), Node::Pow([_, p]) if has(p, x))
    })
}

/// A finite range, for a logarithm that vanishes or is infinite at one end:
/// `x = a + (b - a)*exp(-t)` or the same from the other end.
fn by_exponential(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Option<Found>> {
    let width = c.sub_(b, a);
    if is_infinite(c, a).0 || is_infinite(c, b).1 || facts(&width).positive() != Some(true) {
        return Ok(None);
    }
    // An exponential of `x` becomes one of an exponential, which has no transform
    // here.
    let twice = |n: &Expr| {
        use Func::{Cosh, Coth, Csch, Exp, Sech, Sinh, Tanh};
        matches!(n.node(), Node::Func(Exp | Sinh | Cosh | Tanh | Coth | Sech | Csch, a)
            if has(&a[0], x) && !has_func(&a[0], &[Func::Log]))
    };
    if crate::has_node(f, twice) {
        return Ok(None);
    }
    let t = c.dummy(Some("t"), &[(Fact::Positive, true)], None)?;
    let part = c.mul_(vec![width, c.exp_(&c.neg_(&t))?]);
    for (from, sign) in [(a, 1), (b, -1)] {
        let there = c.add_(vec![from.clone(), c.mul_(vec![c.int(sign), part.clone()])]);
        let g = c.expand_log_(&c.subs_(f, x, &there)?);
        let g = c.mul_(vec![g, part.clone()]);
        if let Some(found) = settled(mellin::half_line(c, &g, &t))?
            && confirmed(c, f, x, (a, b), &found)
        {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// The difference of the one-sided limits of an antiderivative by rules. It may
/// jump inside of the range, which only the quadrature shows: so there must be no
/// parameters. Then [`owen::difference`] takes the jumps out.
fn by_primitive(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Option<Found>> {
    if c.free_symbols(f).iter().any(|s| s != x)
        || !crate::assume::is_number(a)
        || !crate::assume::is_number(b)
    {
        return Ok(None);
    }
    let Some(wanted) = quadrature::integral(c, f, x, a, b) else {
        return Ok(None);
    };
    let range = Some([x.clone(), a.clone(), b.clone()]);
    let Some(primitive) =
        crate::rule_based::verify::within_range(range, || crate::rule_based::primitive(c, f, x))
    else {
        return Ok(None);
    };
    let agrees = |e: &Expr| {
        !illegal(e) && !has(e, x) && number(c, e).is_some_and(|z| quadrature::agrees(z, wanted))
    };
    let plain = difference(c, [&primitive, &primitive], x, [a, b])?.filter(agrees);
    let value = match plain {
        Some(value) => value,
        None => match owen::difference(c, &primitive, x, [a, b])?.filter(agrees) {
            Some(value) => value,
            None => return Ok(None),
        },
    };
    let better = simple_polylogarithms(c, &value)?;
    let mut value = if agrees(&better) { better } else { value };
    if let Some(shorter) = settled(c.simplify(&value, SimplifyOpts::default()).map(Some))?
        && c.count_ops(&shorter) < c.count_ops(&value)
        && agrees(&shorter)
    {
        value = shorter;
    }
    Ok(Some(Found {
        value,
        conditions: vec![],
    }))
}

/// The limit of the second function at `b` from the left less that of the first at
/// `a` from the right.
fn difference(
    c: &Context,
    [first, second]: [&Expr; 2],
    x: &Expr,
    [a, b]: [&Expr; 2],
) -> Result<Option<Expr>> {
    let Some(upper) = settled(c.limit(second, x, b, "-").map(Some))? else {
        return Ok(None);
    };
    let lower = settled(c.limit(first, x, a, "+").map(Some))?;
    Ok(lower.map(|lower| c.sub_(&upper, &lower)))
}

pub(super) fn number(c: &Context, e: &Expr) -> Option<num_complex::Complex64> {
    let z = crate::numeric::complex_value_evalf_bounded(c, e, 64);
    let failed = crate::build::take_pending_error().is_some();
    z.filter(|z| !failed && z.re.is_finite() && z.im.is_finite())
}

/// Values of the parameters, tried in turn.
const SAMPLES: [[(i64, i64); 4]; 8] = [
    [(9, 7), (13, 7), (4, 5), (12, 5)],
    [(-1, 3), (-2, 7), (-5, 11), (-3, 8)],
    [(3, 5), (7, 3), (11, 6), (5, 9)],
    [(1, 3), (2, 7), (5, 11), (3, 8)],
    [(16, 5), (6, 5), (23, 9), (17, 6)],
    [(-3, 5), (4, 7), (-7, 6), (2, 9)],
    [(1, 2), (-5, 7), (6, 5), (-7, 4)],
    [(27, 5), (3, 7), (1, 6), (9, 2)],
];

/// Whether a value agrees with the quadrature at every sample of the
/// parameters where the conditions hold, and at one at least. Where the
/// quadrature finds no value the integral may diverge, so the formula is not
/// taken then either.
fn confirmed(c: &Context, f: &Expr, x: &Expr, (a, b): (&Expr, &Expr), found: &Found) -> bool {
    if illegal(&found.value) || has(&found.value, x) {
        return false;
    }
    let mut parameters: Vec<Expr> = [f, a, b, &found.value]
        .into_iter()
        .flat_map(|e| c.free_symbols(e))
        .filter(|s| s != x)
        .collect();
    parameters.sort_by_cached_key(crate::order::sort_key);
    parameters.dedup();
    if parameters.len() > SAMPLES[0].len() {
        return false;
    }
    // Both signs are looked at where a parameter may have either.
    let signed = parameters.iter().all(|s| {
        facts(s).extended_nonnegative() == Some(true)
            || facts(s).extended_nonpositive() == Some(true)
    });
    let mut agreed = 0;
    for sample in SAMPLES {
        let mut at: ExprMap<Expr> = ExprMap::default();
        for (s, (p, q)) in parameters.iter().zip(sample) {
            let known = facts(s);
            let integer = known.integer() == Some(true);
            let negative = known.negative() == Some(true) || known.nonpositive() == Some(true);
            let positive = known.positive() == Some(true) || known.nonnegative() == Some(true);
            let mut v = if integer { p.abs() / 3 + 1 } else { p };
            if positive {
                v = v.abs();
            } else if negative {
                v = -v.abs();
            }
            at.insert(
                s.clone(),
                c.rat(v.into(), (if integer { 1 } else { q }).into()),
            );
        }
        let there = |e: &Expr| c.xreplace_one(e, &at);
        let truth = c.boolean(true);
        if found
            .conditions
            .iter()
            .any(|e| c.doit(&there(e)).ok().as_ref() != Some(&truth))
        {
            continue;
        }
        let Some(value) = number(c, &there(&found.value)) else {
            return false;
        };
        let Some(wanted) = quadrature::integral(c, &there(f), x, &there(a), &there(b)) else {
            return false;
        };
        if !quadrature::agrees(value, wanted) {
            return false;
        }
        agreed += 1;
        if parameters.is_empty() || signed && agreed == 3 {
            return true;
        }
    }
    agreed > 0
}

pub(super) fn has_func(e: &Expr, list: &[Func]) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|e| matches!(e.node(), Node::Func(f, _) if list.contains(f)))
}

/// Whether `e` has an infinite part, an undefined one, or an operation that
/// wasn't carried out.
pub(super) fn illegal(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|e| {
        matches!(
            e.node(),
            Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            ) | Node::Compound(..)
                | Node::Func(Func::Piecewise, _)
        ) && !matches!(
            e.node(),
            Node::Compound(
                crate::expr::Compound::Tuple | crate::expr::Compound::TupleArg,
                _
            )
        )
    })
}

/// The greatest rational number of which all are integer multiples.
pub(super) fn common_measure(list: &[BigRational]) -> Option<BigRational> {
    let mut out: Option<BigRational> = None;
    for r in list.iter().filter(|r| !r.is_zero()) {
        out = Some(match out {
            None => r.abs(),
            Some(o) => {
                let d: BigInt = o.denom().lcm(r.denom());
                let whole = |v: &BigRational| v.numer() * (&d / v.denom());
                BigRational::new(whole(&o).gcd(&whole(r)), d)
            }
        });
    }
    out
}

/// `g(x) = h(x**m)`: `h` as a function of the same variable, and `m > 0`, the
/// largest one where all powers in `h` are integers.
pub(super) fn power_variable(c: &Context, g: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    let mut exponents: Vec<Expr> = vec![];
    let mut bare = 0usize;
    let mut stack = vec![g.clone()];
    while let Some(e) = stack.pop() {
        if e == *x {
            bare += 1;
            continue;
        }
        if let Node::Pow([b, p]) = e.node()
            && b == x
        {
            if has(p, x) {
                return Ok(None);
            }
            exponents.push(p.clone());
            continue;
        }
        stack.extend(e.args().iter().cloned());
    }
    if bare > 0 {
        exponents.push(c.one());
    }
    let Some(first) = exponents.first().cloned() else {
        return Ok(None);
    };
    let ratios: Option<Vec<BigRational>> = exponents
        .iter()
        .map(|e| c.div_(e, &first).as_number()?.to_big_rational())
        .collect();
    let Some(unit) = ratios.and_then(|r| common_measure(&r)) else {
        return Ok(None);
    };
    let unit = c.number(crate::number::Number::from_big_rational(unit));
    let mut m = c.mul_(vec![unit, first]);
    match (facts(&m).positive(), facts(&m).negative()) {
        (Some(true), _) => (),
        (_, Some(true)) => m = c.neg_(&m),
        _ => return Ok(None),
    }
    let mut map: ExprMap<Expr> = ExprMap::default();
    map.insert(x.clone(), c.pow_(x, &c.div_(&c.one(), &m)));
    for p in exponents {
        map.insert(c.pow_(x, &p), c.pow_(x, &c.div_(&p, &m)));
    }
    Ok(Some((c.xreplace_one(g, &map), m)))
}

/// Gamma functions of numbers and such in fewer terms, if that is shorter.
pub(super) fn first_order(c: &Context, e: &Expr) -> Expr {
    let mut best = e.clone();
    for other in [
        c.gammasimp(e),
        c.expand_func(e, true),
        c.simplify(e, SimplifyOpts::default()),
    ]
    .into_iter()
    .flatten()
    {
        if !illegal(&other) && c.count_ops(&other) < c.count_ops(&best) {
            best = other;
        }
    }
    let _ = crate::build::take_pending_error();
    best
}

/// `e` with the polylogarithms of integer order at `-1`, `I`, and `-I` in
/// terms of zeta functions, Catalan's constant, and at most `polylog(n, I)`.
pub(super) fn simple_polylogarithms(c: &Context, e: &Expr) -> Result<Expr> {
    let (i, minus_i) = (c.imaginary_unit(), c.neg_(&c.imaginary_unit()));
    let mut map: ExprMap<Expr> = ExprMap::default();
    for p in post_order(std::slice::from_ref(e)) {
        let Node::Func(Func::Polylog, a) = p.node() else {
            continue;
        };
        let Some(n) = a[0].as_number().and_then(|n| n.as_integer()?.to_i64()) else {
            continue;
        };
        if !(2..=12).contains(&n) {
            continue;
        }
        // The mean of the values at I and -I is polylog(n, -1)/2**n.
        let two = c.int(2);
        let at_minus_one = c.mul_(vec![
            c.sub_(&c.pow_(&two, &c.int(1 - n)), &c.one()),
            c.func_(Func::Zeta, vec![c.int(n)]),
        ]);
        let mean = c.div_(&at_minus_one, &c.pow_(&two, &c.int(n)));
        let half = if n == 2 {
            Some(c.special(Special::Catalan))
        } else if n % 2 == 1 {
            // Dirichlet's beta function at odd numbers, from the Euler number.
            let euler = c.func_(Func::Euler, vec![c.int(n - 1)]);
            let euler = c.func_(Func::Abs, vec![euler]);
            let factorial = c.func_(Func::Factorial, vec![c.int(n - 1)]);
            let power = c.pow_(&c.div_(&c.pi(), &two), &c.int(n));
            Some(c.mul_(vec![
                c.div_(&euler, &c.mul_(vec![two.clone(), factorial])),
                power,
            ]))
        } else {
            None
        };
        let value = match half {
            _ if a[1] == c.int(-1) => at_minus_one,
            Some(half) if a[1] == i => c.add_(vec![mean, c.mul_(vec![i.clone(), half])]),
            Some(half) if a[1] == minus_i => c.sub_(&mean, &c.mul_(vec![i.clone(), half])),
            None if a[1] == minus_i => c.sub_(
                &c.mul_(vec![two.clone(), mean]),
                &c.func_(Func::Polylog, vec![a[0].clone(), i.clone()]),
            ),
            _ => continue,
        };
        map.insert(p.clone(), value);
    }
    if map.is_empty() {
        return Ok(e.clone());
    }
    Ok(c.expand_(&c.xreplace_one(e, &map)))
}

#[cfg(test)]
#[path = "polar_tests.rs"]
mod polar_tests;
