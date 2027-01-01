//! `_eval_interval(x, a, b)`: an antiderivative evaluated between limits,
//! `F(b) - F(a)`, through `limit` at the endpoints where substitution gives
//! an infinity or NaN, and across the poles and logarithmic singularities
//! inside the interval (`Expr._eval_interval`). A `Piecewise` and an
//! `ExprWithLimits` have their own.
//!
//! Ported from SymPy 1.14 (`sympy/core/expr.py`), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use bela_series::asymptotic::branch_cuts;

use crate::build::compare::is_comparable;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::integral::pole_free::PoleFree;
use crate::traverse::{has, post_order};

fn not_impl(m: &str) -> Error {
    Error::NotImplemented(m.into())
}

/// An antiderivative followed along the interval of integration.
pub(crate) enum Followed {
    Value(Expr),
    /// No function of it or of the integrand has a branch cut to cross.
    Real,
    /// It may cross a branch cut somewhere: the difference of its values at
    /// the ends isn't known to be the integral.
    Unknown,
    /// So may the integrand: the difference is likely not the integral.
    Crossing,
}

/// Finitely many points that include every member of the set `s`, if its
/// form shows them: `{p} ∩ Reals`, `{p} \ A` and `{p | condition}` all lie in
/// `{p}`. A superset is enough for singularities: a point that turns out to
/// be regular adds no jump.
pub(crate) fn finite_superset(c: &crate::Context, s: &Expr) -> Option<Vec<Expr>> {
    match crate::set_node::set_kind(s)? {
        Compound::EmptySet => Some(vec![]),
        Compound::FiniteSet => Some(c.elements(s).to_vec()),
        Compound::Intersection => s.args().iter().find_map(|a| finite_superset(c, a)),
        Compound::Complement => finite_superset(c, &s.args()[0]),
        Compound::ConditionSet => finite_superset(c, &s.args()[2]),
        Compound::Union => {
            let mut all = vec![];
            for a in s.args() {
                all.extend(finite_superset(c, a)?);
            }
            Some(all)
        }
        _ => None,
    }
}

/// Whether `e` has `nan`, `oo`, `-oo`, `zoo` or an `AccumulationBounds`.
pub(crate) fn has_illegal(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        matches!(
            n.node(),
            Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            ) | Node::Compound(Compound::AccumBounds, _)
        )
    })
}

/// Whether substitution at `at` decides an indeterminate form in `e` by itself:
/// it gives 0 for `sqrt(x**2 - a**2)/x` at `oo`, as the infinite
/// `sqrt(oo - a**2)` isn't recognized beside the factor 0, 0 for
/// `exp(sqrt(x**2 + a) - x)`, and 1 for a power with an infinite exponent and the
/// base 1, or an infinite base and the exponent 0.
fn hides_indeterminate(c: &crate::expr::Context, e: &Expr, x: &Expr, at: &Expr) -> Result<bool> {
    for n in post_order(std::slice::from_ref(e)) {
        let there = |part: &Expr| c.subs_(part, x, at);
        match n.node() {
            Node::Mul(factors) if factors.iter().filter(|f| has(f, x)).count() > 1 => {
                let (mut zero, mut infinite) = (false, false);
                for factor in factors.iter().filter(|f| has(f, x)) {
                    let value = there(factor)?;
                    zero |= value.is_zero();
                    infinite |= has_illegal(&value);
                }
                if zero && infinite {
                    return Ok(true);
                }
            }
            Node::Add(terms) if terms.iter().filter(|t| has(t, x)).count() > 1 => {
                let mut infinite = vec![];
                for term in terms.iter().filter(|t| has(t, x)) {
                    let value = there(term)?;
                    if has_illegal(&value) {
                        infinite.push(value);
                    }
                }
                let one_sign = |v: &Expr| {
                    *v == infinite[0]
                        && matches!(
                            v.node(),
                            Node::Special(Special::Infinity | Special::NegativeInfinity)
                        )
                };
                if infinite.len() > 1 && !infinite.iter().all(one_sign) {
                    return Ok(true);
                }
            }
            Node::Pow([base, power]) if has(base, x) && has(power, x) => {
                let (base, power) = (there(base)?, there(power)?);
                if power.is_zero() && (base.is_zero() || has_illegal(&base))
                    || has_illegal(&power) && base == c.one()
                {
                    return Ok(true);
                }
            }
            _ => {}
        }
    }
    Ok(false)
}

fn may_be_zero(b: &bela_ball_eval::Ball) -> bool {
    use bela_ball_eval::Sign;
    !matches!(
        bela_ball_eval::ball_sign(b),
        Ok(Sign::Positive | Sign::Negative)
    )
}

/// Whether the constant `s` is proved to have an imaginary part, so that it
/// isn't a point of the interval.
fn off_axis(s: &Expr) -> bool {
    crate::assume::is_number(s)
        && crate::assume::facts(s).extended_real() != Some(true)
        && bela_ball_eval::evaluate_complex_at(s, &[], 128)
            .is_ok_and(|value| !may_be_zero(&value.im))
}

/// `v`, unless it has a logarithm or negative power of a constant that can't
/// be told apart from zero, as in `log(2 - tan(atan(2)))` written with
/// complex logarithms: the value may be infinite.
fn separated(v: Expr) -> Result<Expr> {
    for n in post_order(std::slice::from_ref(&v)) {
        let u = match n.node() {
            Node::Func(Func::Log, a) => &a[0],
            Node::Pow([b, p]) if crate::assume::facts(p).negative() == Some(true) => b,
            _ => continue,
        };
        if u.args().is_empty()
            || crate::assume::facts(u).zero() == Some(false)
            || post_order(std::slice::from_ref(u))
                .iter()
                .any(|s| matches!(s.node(), Node::Symbol(_)))
        {
            continue;
        }
        if let Ok(value) = bela_ball_eval::evaluate_complex_at(u, &[], 256)
            && may_be_zero(&value.re)
            && may_be_zero(&value.im)
        {
            return Err(not_impl("a singularity too close to tell"));
        }
    }
    Ok(v)
}

/// Where a point is against the segment between two symbolic limits.
enum Place {
    /// Outside, at an end, or not shown to be inside by the limits.
    Outside,
    /// Between them, with `a < b`.
    Forward,
    /// Between them, with `b < a`.
    Backward,
    /// Between them, but their order isn't known.
    Inside,
    /// Outside under this condition.
    If(Expr),
}

/// Whether the set is made of the points `k*n + d` for integers `n`.
fn is_periodic(set: &Expr) -> bool {
    let kinds = |kind: Compound| {
        crate::has_node(
            set,
            |n| matches!(n.node(), Node::Compound(k, _) if *k == kind),
        )
    };
    kinds(Compound::ImageSet) && !kinds(Compound::ConditionSet)
}

/// Expressions with the zeros of the product `zero`: a power with a symbolic
/// exponent, as `(l + x)**a`, is replaced by its base, which can be solved.
fn power_bases(c: &crate::Context, zero: &Expr, x: &Expr) -> Vec<Expr> {
    let base = |factor: &Expr| match factor.node() {
        Node::Pow([base, power]) if power.as_number().is_none() && !has(power, x) => {
            Some(base.clone())
        }
        _ => None,
    };
    let factors = c.make_mul_args(zero);
    if !factors.iter().any(|factor| base(factor).is_some()) {
        return vec![zero.clone()];
    }
    factors
        .iter()
        .filter(|factor| has(factor, x))
        .map(|factor| base(factor).unwrap_or_else(|| factor.clone()))
        .collect()
}

/// Whether `e`, the real or imaginary part of a number, has the angle of a
/// complex number or a part of a root, as in `re(x*sqrt(-1/x))`.
fn is_polar(e: &Expr) -> bool {
    let root = |n: &Expr| matches!(n.node(), Node::Pow([_, p]) if !p.as_number().is_some_and(|q| q.as_integer().is_some()));
    crate::has_node(e, |n| match n.node() {
        Node::Func(Func::Atan2 | Func::Arg, _) => true,
        Node::Func(Func::Re | Func::Im, args) => crate::has_node(&args[0], root),
        _ => false,
    })
}

/// Whether `s` isn't real for nonzero real values of its symbols, as `I*u`:
/// a generic value doesn't have it between real limits.
fn off_axis_for_real(c: &crate::Context, s: &Expr) -> Result<bool> {
    use crate::assume::{Fact, facts};
    let mut plain = vec![];
    for u in c.free_symbols(s) {
        if facts(&u).extended_real().is_none() {
            let real = c.dummy(None, &[(Fact::Real, true), (Fact::Zero, false)], None)?;
            plain.push((u, real));
        }
    }
    if plain.is_empty() {
        return Ok(false);
    }
    let mut value = s.clone();
    for (u, real) in &plain {
        value = c.subs_(&value, u, real)?;
    }
    Ok(facts(&value).extended_real() == Some(false))
}

/// Whether `p` is a negative (`false`) or a positive (`true`) multiple of `q`.
fn multiple(c: &crate::Context, p: &Expr, q: &Expr) -> Result<Option<bool>> {
    let ratio = c.cancel(&c.div_(p, q), &[])?;
    let known = crate::assume::facts(&ratio);
    Ok(if known.negative() == Some(true) {
        Some(false)
    } else if known.positive() == Some(true) {
        Some(true)
    } else {
        None
    })
}

/// The middle and radius of a disk that contains the segment from `a` to `b`,
/// if the limits lie on both sides of a number.
fn disk(c: &crate::Context, a: &Expr, b: &Expr) -> Result<Option<(Expr, Expr)>> {
    let infinite = |e: &Expr| crate::assume::facts(e).infinite() == Some(true);
    if infinite(a) || infinite(b) {
        return Ok(None);
    }
    let abs = |e: &Expr| c.func_(Func::Abs, vec![e.clone()]);
    let sum = c.expand_(&c.add2_(a, b));
    Ok(if crate::assume::is_number(&sum) {
        let middle = c.div_(&sum, &c.int(2));
        let radius = abs(&c.expand_(&c.sub_(b, &middle)));
        Some((middle, radius))
    } else if multiple(c, a, b)? == Some(false) {
        Some((c.zero(), c.func_(Func::Max, vec![abs(a), abs(b)])))
    } else {
        None
    })
}

/// A number between the limits, or at one of them.
fn number_between(c: &crate::Context, a: &Expr, b: &Expr) -> Option<Expr> {
    use crate::assume::{facts, is_number};
    let finite = |e: &&&Expr| is_number(e) && facts(e).finite() == Some(true);
    if let Some(end) = [a, b].iter().find(finite) {
        return Some((*end).clone());
    }
    let split = |p: &Expr, q: &Expr| {
        facts(p).extended_nonpositive() == Some(true)
            && facts(q).extended_nonnegative() == Some(true)
    };
    (split(a, b) || split(b, a)).then(|| c.zero())
}

/// The ends of the segment between `p` and `q` that can be the lower one, and
/// those that can be the upper one.
fn ordered<'a>(c: &crate::Context, p: &'a Expr, q: &'a Expr) -> (Vec<&'a Expr>, Vec<&'a Expr>) {
    if c.is_lt(p, q) == Some(true) {
        (vec![p], vec![q])
    } else if c.is_lt(q, p) == Some(true) {
        (vec![q], vec![p])
    } else {
        (vec![p, q], vec![p, q])
    }
}

/// The condition for `s` to lie outside the real segment from `a` to `b`, for
/// an `s` such as `sqrt(-u)` whose square has simpler parts. Where the sign of
/// a real `s` isn't known, neither `s` nor `-s` may lie on the segment.
fn outside_by_square(c: &crate::Context, s: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
    let square = c.expand_(&c.mul_(vec![s.clone(), s.clone()]));
    let (re, im) = (c.re_(&square), c.im_(&square));
    if is_polar(&re) || is_polar(&im) {
        return Err(not_impl("no simple condition for a singularity"));
    }
    let zero = c.zero();
    let less = |p: &Expr, q: &Expr| c.relational(Compound::StrictLessThan, p, q);
    // The segment from `p` to `q` is on one side of the root of `re`.
    let beside_root = |p: &Expr, q: &Expr| -> Result<Expr> {
        let (lows, highs) = ordered(c, p, q);
        let (mut below, mut above) = (vec![], vec![]);
        for e in highs {
            let smaller = less(&c.pow_(e, &c.int(2)), &re)?;
            below.push(c.and_or(false, vec![less(e, &zero)?, smaller])?);
        }
        for e in lows {
            above.push(less(&zero, e)?);
            above.push(less(&re, &c.pow_(e, &c.int(2)))?);
        }
        c.and_or(false, vec![c.and_or(true, below)?, c.and_or(true, above)?])
    };
    // A real principal square root isn't negative.
    let half = c.rational(1, 2)?;
    let (roots, rest): (Vec<_>, Vec<_>) = c
        .make_mul_args(s)
        .into_iter()
        .partition(|t| matches!(t.node(), Node::Pow([_, p]) if *p == half));
    let scale = c.mul_(rest);
    let sign = if roots.len() == 1 && crate::assume::is_number(&scale) {
        crate::assume::facts(&scale)
            .positive()
            .filter(|_| crate::assume::facts(&scale).extended_real() == Some(true))
    } else {
        None
    };
    let mut beside = vec![];
    if sign != Some(false) {
        beside.push(beside_root(a, b)?);
    }
    if sign != Some(true) {
        beside.push(beside_root(&c.neg_(a), &c.neg_(b))?);
    }
    c.and_or(
        false,
        vec![
            c.relational(Compound::Unequality, &im, &zero)?,
            less(&re, &zero)?,
            c.and_or(true, beside)?,
        ],
    )
}

/// The place of `s` against the segment from `a` to `b`. Limits without
/// assumptions keep the generic value (`log(t)` for `1/y` over `(1, t)`)
/// unless they show themselves that they lie on both sides of a point:
/// `(-w, w)`, or `(1 - w, 1 + w)`.
fn place(c: &crate::Context, s: &Expr, a: &Expr, b: &Expr) -> Result<Place> {
    use crate::assume::facts;
    if s == a || s == b {
        return Ok(Place::Outside);
    }
    let below = |p: &Expr, q: &Expr| c.is_lt(p, q) == Some(true);
    if below(a, s) && below(s, b) {
        return Ok(Place::Forward);
    }
    if below(b, s) && below(s, a) {
        return Ok(Place::Backward);
    }
    let finite = |e: &Expr| facts(e).infinite() != Some(true);
    if finite(a) && finite(b) {
        match multiple(c, &c.sub_(a, s), &c.sub_(b, s))? {
            Some(true) => return Ok(Place::Outside),
            Some(false) => return Ok(Place::Inside),
            None => {}
        }
    }
    if off_axis_for_real(c, s)? {
        return Ok(Place::Outside);
    }
    let real = |e: &Expr| facts(e).extended_real() == Some(true);
    let outside = if real(a) && real(b) {
        let less = |p: &Expr, q: &Expr| c.relational(Compound::StrictLessThan, p, q);
        let no = |e: &Expr| matches!(e.node(), Node::Special(Special::False));
        let (re, im) = (c.re_(s), c.im_(s));
        if is_polar(&re) || is_polar(&im) {
            outside_by_square(c, s, a, b)?
        } else {
            let middle = c.expand_(&c.div_(&c.add2_(a, b), &c.int(2)));
            let mut sides = vec![c.relational(Compound::Unequality, &im, &c.zero())?];
            // Of limits whose order is known, the nearer one is enough.
            let (lows, highs) = ordered(c, a, b);
            // Both limits on one side of `s` put their middle there, too.
            if !no(&less(&middle, &re)?) {
                let all = highs.iter().map(|e| less(e, &re));
                sides.push(c.and_or(true, all.collect::<Result<_>>()?)?);
            }
            if !no(&less(&re, &middle)?) {
                let all = lows.iter().map(|e| less(&re, e));
                sides.push(c.and_or(true, all.collect::<Result<_>>()?)?);
            }
            c.and_or(false, sides)?
        }
    } else if crate::assume::is_number(s)
        && let Some((middle, radius)) = disk(c, a, b)?
    {
        let distance = c.func_(Func::Abs, vec![c.sub_(s, &middle)]);
        c.relational(Compound::StrictLessThan, &radius, &distance)?
    } else {
        return Ok(Place::Outside);
    };
    Ok(match outside.node() {
        Node::Special(Special::True) => Place::Outside,
        Node::Special(Special::False) => Place::Inside,
        _ => Place::If(outside),
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntervalContext {
    /// `e._eval_interval(x, a, b)`, for the bindings.
    fn eval_interval_of(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr>;
}

impl IntervalContext for crate::Context {
    fn eval_interval_of(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        self.check_all([e, x])?;
        self.check_all(a.into_iter().chain(b))?;
        self.eval_interval(e, x, a, b)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntervalContextInternal {
    /// `e._eval_interval(x, a, b)` for any expression: a `Piecewise`, an
    /// `ExprWithLimits`, or `Expr._eval_interval`.
    fn eval_interval(&self, e: &Expr, x: &Expr, a: Option<&Expr>, b: Option<&Expr>)
    -> Result<Expr>;
    /// `Expr._eval_interval(x, a, b)`; NotImplemented when a singularity
    /// may or may not lie inside the interval.
    fn expr_eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr>;
    /// `expr_eval_interval` with the condition under which the value holds:
    /// `Some(c)` when finite parameter-dependent singularities could not be
    /// placed against the limits (the value is right when each lies
    /// strictly outside `[min(a, b), max(a, b)]`). The conditions `placed`
    /// keep the poles of the integrand out, and are part of it.
    fn expr_eval_interval_cond(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
        placed: &[PoleFree],
    ) -> Result<(Expr, Option<Expr>)>;
    /// For symbolic limits: what the singularities of `e` known to lie
    /// between them add to `e(b) - e(a)`, and the conditions under which the
    /// others lie outside.
    fn symbolic_crossings(
        &self,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<(Expr, Vec<Expr>)>;
    /// Of infinitely many points `set`, those next to a number between
    /// symbolic limits at which `e` is infinite or jumps.
    fn nearest_crossings(
        &self,
        e: &Expr,
        x: &Expr,
        set: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Vec<Expr>>;
    /// `e` at the end `at` of the interval, or its limit from inside (from
    /// the right when `plus`) where the value is infinite or undefined.
    fn end_value(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr>;
    /// The limit of `e` at `at` from the right (`plus`) or left.
    fn one_sided(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr>;
    /// The antiderivative `e` of `f` between `a` and `b`, followed across
    /// the branch cuts of its functions and of those of `f` (see
    /// `integral::path`).
    fn eval_followed(&self, f: &Expr, e: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Followed>;
    /// The zeros in `[min(a, b), max(a, b)]` of the `singular_conditions`
    /// of `e`, in the order of their `FiniteSet`; `None` when
    /// they cannot be determined (`solveset` fails or doesn't give a finite
    /// set): unknown, never "no singularities".
    fn interval_singularities(
        &self,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Vec<Expr>>>;
    /// Expressions whose real zeros include every point where `e` can be
    /// infinite or jump: the denominator of `e.cancel()` and of the
    /// arguments of its functions, the arguments of its logarithms, the
    /// poles of its tangents, and the singular points of `Ei`, `li`, ...
    fn singular_conditions(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>>;
}

impl IntervalContextInternal for crate::Context {
    fn eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        match e.node() {
            Node::Func(Func::Piecewise, _) => self.piecewise_eval_interval(e, x, a, b),
            Node::Compound(k, _) if k.has_limits() => self.limits_eval_interval(e, x, a, b),
            _ => self.expr_eval_interval(e, x, a, b),
        }
    }
    fn expr_eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        match self.expr_eval_interval_cond(e, x, a, b, &[])? {
            (value, None) => Ok(value),
            // Between symbolic limits, the generic value.
            (value, Some(_)) if ![a, b].into_iter().flatten().all(is_comparable) => Ok(value),
            (_, Some(_)) => Err(not_impl("could not place a singularity against the limits")),
        }
    }
    fn symbolic_crossings(
        &self,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<(Expr, Vec<Expr>)> {
        let (mut jumps, mut conditions) = (vec![], vec![]);
        let mut points: Vec<Expr> = vec![];
        let zeros = self.singular_conditions(e, x)?;
        for zero in zeros.iter().flat_map(|zero| power_bases(self, zero, x)) {
            let Ok(set) = self.solveset_real(&zero, x) else {
                continue;
            };
            let found = match finite_superset(self, &set) {
                Some(found) => found,
                None if is_periodic(&set) => self.nearest_crossings(e, x, &set, a, b)?,
                None => continue,
            };
            for s in found {
                if !has_illegal(&s) && !points.contains(&s) {
                    points.push(s);
                }
            }
        }
        for s in points {
            let place = place(self, &s, a, b)?;
            if matches!(place, Place::Outside) {
                continue;
            }
            let below = self.one_sided(e, x, &s, false);
            let above = self.one_sided(e, x, &s, true);
            let infinite = [&below, &above]
                .iter()
                .any(|side| side.as_ref().is_ok_and(has_illegal));
            let sides = below.and_then(|below| Ok((below, above?)));
            if matches!(&sides, Ok((below, above)) if below == above && !has_illegal(below)) {
                continue;
            }
            if crate::integration::is_density()
                && infinite
                && matches!(place, Place::If(_) | Place::Inside)
            {
                continue;
            }
            match place {
                Place::Outside => {}
                Place::If(outside) => conditions.push(outside),
                Place::Forward => {
                    let (below, above) = sides?;
                    jumps.extend([below, self.neg_(&above)]);
                }
                Place::Backward => {
                    let (below, above) = sides?;
                    jumps.extend([above, self.neg_(&below)]);
                }
                Place::Inside => {
                    return Err(not_impl("a singularity between limits of unknown order"));
                }
            }
        }
        Ok((self.add_(jumps), conditions))
    }
    fn nearest_crossings(
        &self,
        e: &Expr,
        x: &Expr,
        set: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Vec<Expr>> {
        let real = |e: &Expr| crate::assume::facts(e).extended_real() == Some(true);
        let middle = if real(a) && real(b) {
            number_between(self, a, b)
        } else if let Some((middle, _)) = disk(self, a, b)? {
            Some(middle)
        } else {
            return Ok(vec![]);
        };
        let unplaced = || not_impl("could not place infinitely many singularities");
        let middle = middle.ok_or_else(unplaced)?;
        // The nearest singular point on each side, in growing windows.
        for width in [4, 40, 400] {
            let (lo, hi) = (
                self.sub_(&middle, &self.int(width)),
                self.add2_(&middle, &self.int(width)),
            );
            let window = self.interval(&lo, &hi, false, false)?;
            let near = self.intersect2(set, &window)?;
            let mut near = finite_superset(self, &near).ok_or_else(unplaced)?;
            near.retain(crate::assume::is_number);
            let mut found = vec![];
            let mut sides = 0;
            for right in [false, true] {
                let mut side: Vec<&Expr> = near
                    .iter()
                    .filter(|s| {
                        self.is_lt(
                            if right { &middle } else { s },
                            if right { s } else { &middle },
                        ) == Some(true)
                    })
                    .collect();
                side.sort_by(|p, q| {
                    if p == q {
                        std::cmp::Ordering::Equal
                    } else if (self.is_lt(p, q) == Some(true)) == right {
                        std::cmp::Ordering::Less
                    } else {
                        std::cmp::Ordering::Greater
                    }
                });
                for s in side {
                    let below = self.one_sided(e, x, s, false);
                    let above = self.one_sided(e, x, s, true);
                    if !matches!((&below, &above), (Ok(p), Ok(q)) if p == q && !has_illegal(p)) {
                        found.push(s.clone());
                        sides += 1;
                        break;
                    }
                }
            }
            if sides == 2 || width == 400 || (width == 40 && near.len() > 4 && sides == 0) {
                if near.contains(&middle) {
                    found.push(middle);
                }
                return Ok(found);
            }
        }
        Ok(vec![])
    }
    fn end_value(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr> {
        let v = self.subs_(e, x, at)?;
        if !has_illegal(&v)
            && !hides_indeterminate(self, e, x, at)?
            && !branch_cuts::reaches_cut(self, e, x, at)?
        {
            return separated(v);
        }
        self.one_sided(e, x, at, plus)
    }
    fn one_sided(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr> {
        let v = self.limit(e, x, at, if plus { "+" } else { "-" })?;
        if super::has_node(e, |n| matches!(n.node(), Node::Special(Special::NaN))) {
            return Ok(v);
        }
        // `oo - oo*I`: the terms were bounded one by one.
        let mixed = matches!(v.node(), Node::Add(terms)
            if terms.iter().filter(|t| has_illegal(t)).count() > 1);
        if mixed
            || matches!(
                v.node(),
                Node::Compound(Compound::Limit, _) | Node::Special(Special::NaN)
            )
        {
            return Err(not_impl("Could not compute limit"));
        }
        separated(v)
    }
    fn eval_followed(&self, f: &Expr, e: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Followed> {
        use super::integral::path::{Continuation, continue_along};
        let pieces = match continue_along(self, f, e, x, a, b)? {
            Continuation::Pieces(pieces) => pieces,
            Continuation::Real => return Ok(Followed::Real),
            Continuation::Unknown => return Ok(Followed::Unknown),
            Continuation::Crossing => return Ok(Followed::Crossing),
        };
        let Some(points) = self.interval_singularities(e, x, a, b)? else {
            return Ok(Followed::Unknown);
        };
        let mut terms = vec![];
        for (left, right, p, q) in pieces {
            let forward = self.is_lt(&p, &q) == Some(true);
            for s in &points {
                let (lo, hi) = if forward { (&p, &q) } else { (&q, &p) };
                match (self.is_lt(lo, s), self.is_lt(s, hi)) {
                    (Some(false), _) | (_, Some(false)) => continue,
                    (Some(true), Some(true)) => {}
                    _ => return Ok(Followed::Unknown),
                }
                // Only a pole: the followed function is another one on its
                // other side, so a finite jump can't be read off.
                let above = self.one_sided(e, x, s, true)?;
                let below = self.one_sided(e, x, s, false)?;
                if above != below || has_illegal(&above) {
                    if !has_illegal(&above) && !has_illegal(&below) {
                        return Ok(Followed::Unknown);
                    }
                    let (first, second) = if forward {
                        (below, above)
                    } else {
                        (above, below)
                    };
                    terms.extend([first, self.neg_(&second)]);
                }
            }
            terms.push(self.end_value(&right, x, &q, !forward)?);
            terms.push(self.neg_(&self.end_value(&left, x, &p, forward)?));
        }
        Ok(Followed::Value(self.add_(terms)))
    }
    fn expr_eval_interval_cond(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
        placed: &[PoleFree],
    ) -> Result<(Expr, Option<Expr>)> {
        if a.is_none() && b.is_none() {
            return Err(Error::InvalidArgument(
                "Both interval ends cannot be None.".into(),
            ));
        }
        // `(a < b) != False`, with a missing end counting as not False.
        let forward = match (a, b) {
            (Some(a), Some(b)) => self.is_lt(a, b) != Some(false),
            _ => true,
        };
        let endpoint = |c: Option<&Expr>, left: bool| -> Result<Expr> {
            match c {
                Some(c) => self.end_value(e, x, c, forward == left),
                None => Ok(self.zero()),
            }
        };
        if let (Some(a), Some(b)) = (a, b)
            && a == b
        {
            return Ok((self.zero(), None));
        }
        let va = endpoint(a, true)?;
        if matches!(va.node(), Node::Special(Special::NaN)) {
            return Ok((va, None));
        }
        let vb = endpoint(b, false)?;
        // `(a and b) is None`
        let (a, b) = match (a, b) {
            (Some(a), Some(b)) => (a, b),
            _ => return Ok((self.sub_(&vb, &va), None)),
        };
        let mut value = self.sub_(&vb, &va);
        // Conditions `s < lo or s > hi` for the undecided points.
        let mut outside = vec![];
        if is_comparable(a) && is_comparable(b) {
            // A singularity search that cannot decide (an unsolved
            // equation, a non-finite solution set, a point whose position
            // against the limits is unknown) must never be read as "no
            // jumps": F(b) - F(a) would be returned across a hidden one.
            let Some(points) = self.interval_singularities(e, x, a, b)? else {
                return Err(not_impl(
                    "could not locate the singularities of the antiderivative",
                ));
            };
            for s in points {
                if matches!(value.node(), Node::Special(Special::NaN)) {
                    break;
                }
                // `Some(true)`: strictly between; `Some(false)`: outside or
                // at an end; `None`: undecided.
                let inside = |lo: &Expr, hi: &Expr| -> Option<bool> {
                    match (self.is_lt(lo, &s), self.is_lt(&s, hi)) {
                        (Some(true), Some(true)) => Some(true),
                        (Some(false), _) | (_, Some(false)) => Some(false),
                        _ => None,
                    }
                };
                let (Some(fwd), Some(bwd)) = (inside(a, b), inside(b, a)) else {
                    // A finite point depending on parameters: the value
                    // holds only while it stays out of the interval. For a
                    // pole of the integrand that is known already.
                    if placed
                        .iter()
                        .any(|pole| self.expand_(&self.xreplace1(&pole.factor, x, &s)).is_zero())
                    {
                        continue;
                    }
                    let (lo, hi) = if self.is_lt(b, a) == Some(true) {
                        (b, a)
                    } else {
                        (a, b)
                    };
                    // Real and imaginary parts keep every comparison real
                    // (`solveset` over the reals may give a point that is
                    // real only for some parameter values).
                    let (re, im) = (self.re_(&s), self.im_(&s));
                    if is_polar(&re) || is_polar(&im) {
                        outside.push(outside_by_square(self, &s, a, b)?);
                        continue;
                    }
                    let off_axis = self.relational(Compound::Unequality, &im, &self.zero())?;
                    let below = self.relational(Compound::StrictLessThan, &re, lo)?;
                    let above = self.relational(Compound::StrictLessThan, hi, &re)?;
                    outside.push(self.and_or(false, vec![off_axis, below, above])?);
                    continue;
                };
                if fwd {
                    let r = self.one_sided(e, x, &s, true)?;
                    let l = self.one_sided(e, x, &s, false)?;
                    value = self.add_(vec![value, self.neg_(&r), l]);
                } else if bwd {
                    let r = self.one_sided(e, x, &s, true)?;
                    let l = self.one_sided(e, x, &s, false)?;
                    value = self.add_(vec![value, r, self.neg_(&l)]);
                }
            }
        } else if !matches!(value.node(), Node::Special(Special::NaN)) {
            let (jumps, conditions) = self.symbolic_crossings(e, x, a, b)?;
            value = self.add_(vec![value, jumps]);
            outside = conditions;
        }
        let conditions = placed.iter().map(|pole| pole.condition.clone());
        outside.extend(conditions.filter(|e| !matches!(e.node(), Node::Special(Special::True))));
        let cond = if outside.is_empty() {
            None
        } else {
            // The value doesn't hold for parameters at which it, or a point
            // that was compared, is not defined.
            let known = self.and_or(true, outside.clone())?;
            // What is left to say about `base != 0` beside the conditions: the
            // zeros that they don't exclude, or `None` for `base != 0` itself.
            let left_out = |base: &Expr| -> Option<Vec<(Expr, Expr)>> {
                let symbols = self.free_symbols(base);
                symbols.iter().find_map(|a| {
                    let zeros = crate::ext::solve::solveset_complex(self, base, a).ok()?;
                    let mut zeros = finite_superset(self, &zeros)?;
                    let count = zeros.len();
                    zeros.retain(|zero| {
                        // The assumptions on the parameter may exclude the zero.
                        if self.is_eq(a, zero) == Some(false) {
                            return false;
                        }
                        // The conditions at a root of a polynomial without
                        // radicals take far longer to decide than the integral.
                        let implicit = post_order(std::slice::from_ref(zero))
                            .iter()
                            .any(|n| matches!(n.node(), Node::Compound(Compound::CRootOf, _)));
                        implicit
                            || !self
                                .subs_(&known, a, zero)
                                .is_ok_and(|e| matches!(e.node(), Node::Special(Special::False)))
                    });
                    // With another parameter the zeros may not be all of them.
                    (zeros.is_empty() && count > 0 || zeros.len() < count && symbols.len() == 1)
                        .then(|| zeros.into_iter().map(|zero| (a.clone(), zero)).collect())
                })
            };
            // A denominator of `e` vanishes at a limit only at a point that was
            // compared with it.
            let mut compared = vec![];
            if !(is_comparable(a) && is_comparable(b)) {
                for n in post_order(std::slice::from_ref(e)) {
                    if let Node::Pow([base, power]) = n.node()
                        && has(base, x)
                        && crate::assume::facts(power).negative() == Some(true)
                    {
                        compared.extend([self.subs_(base, x, a)?, self.subs_(base, x, b)?]);
                    }
                }
            }
            let mut defined = vec![];
            for n in post_order(&[&[value.clone()], &outside[..]].concat()) {
                if let Node::Pow([base, power]) = n.node()
                    && crate::assume::facts(power).negative() == Some(true)
                    && !has(base, x)
                    && !self.free_symbols(base).is_empty()
                    && !compared.contains(base)
                {
                    for (side, zero) in
                        left_out(base).unwrap_or_else(|| vec![(base.clone(), self.zero())])
                    {
                        let nonzero = self.relational(Compound::Unequality, &side, &zero)?;
                        if !defined.contains(&nonzero) {
                            defined.push(nonzero);
                        }
                    }
                }
                // A root goes to infinity where the leading coefficient of
                // the polynomial of a `RootSum` vanishes.
                if let Node::Compound(Compound::RootSum, args) = n.node()
                    && let Some(p) = self.as_poly_opt(&args[0], std::slice::from_ref(&args[2]))?
                    && let leading = self.poly_lc(&p)
                    && let symbols = self.free_symbols(&leading).into_iter().collect::<Vec<_>>()
                    && !symbols.is_empty()
                {
                    let zeros = left_out(&leading).unwrap_or_else(|| {
                        let one = match &symbols[..] {
                            [a] => crate::ext::solve::solveset_complex(self, &leading, a)
                                .ok()
                                .and_then(|s| finite_superset(self, &s)),
                            _ => None,
                        };
                        match one {
                            Some(zeros) => zeros
                                .into_iter()
                                .map(|zero| (symbols[0].clone(), zero))
                                .collect(),
                            None => vec![(leading.clone(), self.zero())],
                        }
                    });
                    for (side, value) in zeros {
                        let other = self.relational(Compound::Unequality, &side, &value)?;
                        if !defined.contains(&other) {
                            defined.push(other);
                        }
                    }
                }
            }
            outside.splice(0..0, defined);
            Some(self.and_or(true, outside)?)
        };
        Ok((value, cond))
    }
    fn singular_conditions(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let mut zeros = vec![self.as_numer_denom(&self.cancel(e, &[])?).1];
        // Logs and tangents under a `Lambda` (a `RootSum` antiderivative)
        // depend on its bound variable: not real points of the interval.
        let free = self.free_symbols(e);
        let bound = |u: &Expr| self.free_symbols(u).iter().any(|s| !free.contains(s));
        let one = self.one();
        let real = self.dummy(None, &[(crate::assume::Fact::Real, true)], None)?;
        let func = |f: Func, u: &Expr| self.func_(f, vec![u.clone()]);
        for n in post_order(std::slice::from_ref(e)) {
            let arguments = match n.node() {
                Node::Func(_, args) => args.as_ref(),
                Node::Pow(args) => &args[..],
                _ => continue,
            };
            let Some(u) = arguments.last() else { continue };
            if !has(&n, x) || bound(&n) {
                continue;
            }
            match n.node() {
                Node::Func(Func::Log, _) => zeros.push(u.clone()),
                // The poles of tan/sec (cos u = 0) and cot/csc (sin u = 0):
                // a tan(x/2) (Weierstrass) antiderivative jumps there.
                Node::Func(Func::Tan | Func::Sec, _) => zeros.push(func(Func::Cos, u)),
                Node::Func(Func::Cot | Func::Csc, _) => zeros.push(func(Func::Sin, u)),
                // `acot` and `sign` jump at zero; the others are infinite
                // there. The jump of a `Heaviside` belongs to the integral:
                // it comes from a `DiracDelta`.
                Node::Func(
                    Func::Acot
                    | Func::Sign
                    | Func::Ei
                    | Func::Ci
                    | Func::Chi
                    | Func::Expint
                    | Func::Uppergamma
                    | Func::Bessely
                    | Func::Besselk,
                    _,
                ) => zeros.push(u.clone()),
                Node::Func(Func::LogIntegral, _) => zeros.push(self.sub_(u, &one)),
                Node::Func(Func::Atanh | Func::Acoth, _) => {
                    zeros.push(self.sub_(u, &one));
                    zeros.push(self.add2_(u, &one));
                    if matches!(n.node(), Node::Func(Func::Acoth, _)) {
                        // The two real approaches to zero are on opposite
                        // sides of the cut after the reciprocal in acoth.
                        zeros.push(u.clone());
                    }
                }
                _ => {}
            }
            // `atan(u)`, `acot(u)`, and `owens_t(h, u)` are infinite at
            // `u = +-I`, which `sqrt(x)` reaches for a negative `x`.
            if matches!(
                n.node(),
                Node::Func(Func::Atan | Func::Acot | Func::OwensT, _)
            ) && crate::assume::facts(&self.xreplace1(u, x, &real)).extended_real() != Some(true)
            {
                let square = self.expand_(&self.mul_(vec![u.clone(), u.clone()]));
                zeros.push(self.add2_(&square, &one));
            }
            // A pole inside an argument: `Ei(1/x)`, `atan(1/x)`.
            for u in arguments.iter().filter(|u| {
                has(u, x)
                    && post_order(std::slice::from_ref(*u)).iter().any(|p| {
                        matches!(p.node(), Node::Pow([base, power])
                            if has(base, x) && crate::assume::facts(power).negative() != Some(false))
                    })
            }) {
                let den = self.as_numer_denom(u).1;
                if has(&den, x) {
                    zeros.push(den);
                }
            }
        }
        zeros.extend(branch_cuts::cut_crossings(self, e, x)?);
        let mut seen: Vec<Expr> = vec![];
        zeros.retain(|z| {
            let new = has(z, x) && !seen.contains(z);
            if new {
                seen.push(z.clone());
            }
            new
        });
        Ok(zeros)
    }
    fn interval_singularities(
        &self,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Vec<Expr>>> {
        let domain = if self.is_lt(a, b) == Some(true) {
            self.interval(a, b, false, false)?
        } else {
            self.interval(b, a, false, false)?
        };
        // The real zeros of `f` that may lie in the interval: a finite
        // solution set as it is (points decidedly outside are dropped by the
        // caller, undecided ones become conditions); otherwise its
        // intersection with the interval, which must be finite.
        let solve = |f: &Expr| -> Option<Expr> {
            let s = self.solveset_real(f, x).ok()?;
            if let Some(points) = finite_superset(self, &s)
                && !points.iter().any(has_illegal)
            {
                return self.finite_set(points, true).ok();
            }
            self.intersect2(&s, &domain).ok()
        };
        let mut sets = vec![];
        for zero in self.singular_conditions(e, x)? {
            sets.push(solve(&zero));
        }
        let mut total = self.empty_set();
        for s in sets {
            let Some(s) = s else {
                return Ok(None);
            };
            total = self.union2(&total, &s)?;
        }
        Ok(match crate::set_node::set_kind(&total) {
            Some(Compound::FiniteSet) => Some(
                self.elements(&total)
                    .iter()
                    .filter(|s| !off_axis(s))
                    .cloned()
                    .collect(),
            ),
            Some(Compound::EmptySet) => Some(vec![]),
            _ => None,
        })
    }
}
