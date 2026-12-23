//! The check of an antiderivative: its derivative against the integrand at
//! points on both sides of zero and in every quadrant, for parameters of both
//! signs and off the real line. The principal value of every function is
//! used, so an answer right on one branch only fails.
#[allow(unused_imports)]
use crate::prelude::*;
use num_complex::Complex64;

use crate::assume::facts;
use crate::expr::{Context, Expr, Node};
use crate::hash::ExprMap;
use crate::number::Number;

/// The relative difference still taken for rounding.
const CLOSE: f64 = 1e-8;
/// At least this many points must confirm an answer.
const CONFIRMATIONS: usize = 4;
/// Largest value `evalf` may leave unevaluated at a point.
const UNEVALUATED_NODES: usize = 64;
/// The precision in bits past which a value is given up.
const PRECISION: i64 = 256;
/// How many values one check may ask `evalf` for.
const EVALUATIONS: usize = 200;
/// And how many when it is only where on the real line an answer is real.
const REAL_EVALUATIONS: usize = 60;

/// `re + im*I`, both over the same denominator.
type Point = (i64, i64, i64);

const REAL: [Point; 7] = [
    (3, 0, 11),
    (17, 0, 11),
    (41, 0, 7),
    (-5, 0, 13),
    (-19, 0, 11),
    (9, 0, 10),
    (-51, 0, 7),
];
const COMPLEX: [Point; 4] = [(5, 4, 13), (-7, 9, 11), (12, -7, 9), (-4, -3, 17)];

/// How the parameters are chosen: all positive, all negative, mixed signs,
/// and off the real line.
const DIRECTIONS: usize = 5;
/// The first ones, with real parameters.
const REAL_DIRECTIONS: usize = 4;
/// Further real values of the parameters, for finding out where an answer is
/// real: the even ones and the odd ones of different sizes, so that the
/// discriminants and factors they form take both signs.
const SPREAD: [(i64, i64, i64); 6] = [
    (38, 3, 10),
    (3, 38, 10),
    (-13, -35, 10),
    (-35, -13, 10),
    (3, -38, 10),
    (-38, 3, 10),
];

/// The value of parameter number `i`, or `None` when no value modelled here
/// agrees with its assumptions.
fn parameter(s: &Expr, i: usize, direction: usize) -> Option<Point> {
    let known = facts(s);
    let k = i as i64;
    let positive = (9 + 4 * k, 0, 7);
    let negative = (-(8 + 5 * k), 0, 9);
    let integer = known.integer() == Some(true);
    if integer {
        let v = if (direction + i) % 2 == 0 {
            2 + k
        } else {
            -3 - k
        };
        let v = match (known.positive(), known.negative()) {
            (Some(true), _) => v.abs(),
            (_, Some(true)) => -v.abs(),
            _ if known.nonnegative() == Some(true) => v.abs(),
            _ if known.nonpositive() == Some(true) => -v.abs(),
            _ => v,
        };
        let parity_known = known.even().is_some() || known.odd().is_some();
        return (!parity_known && known.prime() != Some(true)).then_some((v, 0, 1));
    }
    if known.positive() == Some(true) || known.nonnegative() == Some(true) {
        return Some(positive);
    }
    if known.negative() == Some(true) || known.nonpositive() == Some(true) {
        return Some(negative);
    }
    if known.imaginary() == Some(true) {
        return Some((0, 9 + 4 * k, 7));
    }
    if known.rational() == Some(false) || known.algebraic() == Some(false) {
        return None;
    }
    let real = known.real() == Some(true);
    Some(match direction {
        0 => positive,
        1 => negative,
        2 if i % 2 == 0 => positive,
        2 => negative,
        3 if i % 2 == 0 => negative,
        3 => positive,
        _ if real => positive,
        _ if i % 2 == 0 => (6 + 2 * k, 5 + k, 7),
        _ => (-(5 + k), 7 + 2 * k, 9),
    })
}

/// A value for parameter number `i` by its size, with the sign that its
/// assumptions ask for.
fn spread(s: &Expr, i: usize, (even, odd, d): (i64, i64, i64)) -> Option<Point> {
    let (n, _, _) = parameter(s, i, 0)?;
    let v = if i % 2 == 0 { even } else { odd };
    let known = facts(s);
    if known.integer() == Some(true) {
        return parameter(s, i, usize::from(v < 0));
    }
    let signed = known.positive() == Some(true)
        || known.nonnegative() == Some(true)
        || known.negative() == Some(true)
        || known.nonpositive() == Some(true);
    Some((if signed { v.abs() * n.signum() } else { v }, 0, d))
}

fn number(c: &Context, (re, im, d): Point) -> Expr {
    let re = c.rat(re.into(), d.into());
    if im == 0 {
        return re;
    }
    let im = c.rat(im.into(), d.into());
    c.add_(vec![re, c.mul_(vec![im, c.imaginary_unit()])])
}

/// The values of the subexpressions `evalf` was asked for, at one point or
/// with only some of the symbols, and how often it may still be asked.
struct Evaluated {
    known: ExprMap<Option<Complex64>>,
    left: usize,
    /// Never use double precision.
    exactly: bool,
}

/// The value of `e` with its symbols replaced, `None` unless finite. Double
/// precision with a bound on the error decides nearly every value; `evalf`
/// has the functions it doesn't know and the values it leaves open.
fn value(
    c: &Context,
    e: &Expr,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<Complex64> {
    let mut by_evalf = |e: &Expr| -> Option<Complex64> {
        let e = crate::subs::xreplace(std::slice::from_ref(e), at)
            .ok()?
            .pop()?;
        if let Some(n) = e.as_number() {
            return Some(Complex64::new(n.to_f64(), 0.0)).filter(|z| z.re.is_finite());
        }
        if let Some(z) = evaluated.known.get(&e) {
            return *z;
        }
        evaluated.left = evaluated.left.checked_sub(1)?;
        let (z, capped) = crate::build::evalf::with_precision_ceiling(PRECISION, || {
            crate::numeric::complex_value_evalf_bounded(c, &e, UNEVALUATED_NODES)
        });
        let failed = crate::build::take_pending_error().is_some();
        let z = z.filter(|z| !capped && !failed && z.re.is_finite() && z.im.is_finite());
        evaluated.known.insert(e, z);
        z
    };
    if evaluated.exactly {
        return by_evalf(e);
    }
    let mut values: Vec<(Expr, Expr)> = at.iter().map(|(s, v)| (s.clone(), v.clone())).collect();
    let series = super::series::hypergeometric(e);
    if series.is_empty() {
        return crate::meijer::probe_float::value_at(e, &values, &mut by_evalf)
            .or_else(|| by_evalf(e));
    }
    // Each hypergeometric function by itself, and then the rest around them.
    let mut placeholders: ExprMap<Expr> = ExprMap::default();
    for h in series {
        let there = crate::subs::xreplace(std::slice::from_ref(&h), at)
            .ok()?
            .pop()?;
        let z = super::series::value(&there).or_else(|| by_evalf(&there))?;
        let z = c.add_(vec![
            c.number(Number::float(z.re)?),
            c.mul_(vec![c.number(Number::float(z.im)?), c.imaginary_unit()]),
        ]);
        let placeholder = c.dummy(Some("h"), &[], None).ok()?;
        values.push((placeholder.clone(), z));
        placeholders.insert(h, placeholder);
    }
    let around = crate::subs::xreplace(std::slice::from_ref(e), &placeholders)
        .ok()?
        .pop()?;
    crate::meijer::probe_float::value_at(&around, &values, &mut by_evalf).or_else(|| by_evalf(e))
}

fn far(a: Complex64, b: Complex64) -> bool {
    (a - b).norm() > CLOSE * 1f64.max(a.norm()).max(b.norm())
}

/// Whether `f` jumps at the point, so that its value there belongs to one
/// side of a cut only.
fn on_cut(
    c: &Context,
    f: &Expr,
    x: &Expr,
    x0: Point,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> bool {
    let mut side = |sign: i64| {
        let mut at = at.clone();
        let shift = c.mul_(vec![
            c.rat(sign.into(), 10_000_000.into()),
            c.imaginary_unit(),
        ]);
        at.insert(x.clone(), c.add_(vec![number(c, x0), shift]));
        value(c, f, &at, evaluated)
    };
    match (side(1), side(-1)) {
        (Some(u), Some(l)) => (u - l).norm() > 1e-3 * u.norm().max(l.norm()),
        _ => false,
    }
}

fn parameters_of(c: &Context, f: &Expr, x: &Expr) -> Vec<Expr> {
    let mut parameters: Vec<Expr> = c.free_symbols(f).into_iter().filter(|s| s != x).collect();
    parameters.sort_by_cached_key(crate::order::sort_key);
    parameters
}

/// Whether the assumptions on `x` allow the point.
fn allowed(x: &Expr, p: &Point) -> bool {
    let known = facts(x);
    !(known.real() == Some(true) && p.1 != 0
        || known.nonnegative() == Some(true) && p.0 < 0
        || known.nonpositive() == Some(true) && p.0 > 0)
}

fn is_real(z: Complex64) -> bool {
    z.im.abs() <= CLOSE * z.norm()
}

/// `each` for every real point, with real parameters, where `f` is real, until
/// it returns false. It is given a function that has the value of an
/// expression there, `None` unless known.
fn at_real_points(
    c: &Context,
    f: &Expr,
    x: &Expr,
    exactly: bool,
    mut each: impl FnMut(&mut dyn FnMut(&Expr) -> Option<Complex64>) -> bool,
) {
    let parameters = parameters_of(c, f, x);
    let mut evaluated = Evaluated {
        known: ExprMap::default(),
        left: REAL_EVALUATIONS,
        exactly,
    };
    let directions = if parameters.is_empty() {
        1
    } else {
        REAL_DIRECTIONS + SPREAD.len()
    };
    for direction in 0..directions {
        let mut at: ExprMap<Expr> = ExprMap::default();
        for (i, s) in parameters.iter().enumerate() {
            let value = if direction < REAL_DIRECTIONS {
                parameter(s, i, direction)
            } else {
                spread(s, i, SPREAD[direction - REAL_DIRECTIONS])
            };
            match value {
                Some(p) if p.1 == 0 => at.insert(s.clone(), number(c, p)),
                _ => return,
            };
        }
        for p in REAL.iter().filter(|p| allowed(x, p)) {
            at.insert(x.clone(), number(c, *p));
            let mut value_there = |e: &Expr| value(c, e, &at, &mut evaluated);
            if value_there(f).is_some_and(is_real) && !each(&mut value_there) {
                return;
            }
        }
    }
}

/// Whether `u` is outside `-1..1` wherever it is real at a real point with a
/// real `f`, and at two such points at least.
pub(super) fn outside_unit_interval(c: &Context, f: &Expr, x: &Expr, u: &Expr) -> bool {
    let (mut outside, mut inside) = (0, false);
    at_real_points(c, f, x, false, |value| {
        match value(u).filter(|z| is_real(*z)) {
            Some(z) if z.re.abs() > 1.0 => outside += 1,
            Some(_) => inside = true,
            None => (),
        }
        !inside
    });
    !inside && outside >= 2
}

/// Whether the answer `e` is not real at some real point with a real `f`.
pub(super) fn leaves_the_reals(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> bool {
    let mut left = false;
    at_real_points(c, f, x, false, |value| {
        left = value(e).is_some_and(|z| !is_real(z));
        !left
    });
    left
}

/// At how many of the real points with a real `f` only `a` is real, and at
/// how many only `b`.
pub(super) fn only_one_real(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> (usize, usize) {
    let (mut only_a, mut only_b) = (0, 0);
    at_real_points(c, f, x, false, |value| {
        if let (Some(a), Some(b)) = (value(a), value(b)) {
            only_a += usize::from(is_real(a) && !is_real(b));
            only_b += usize::from(is_real(b) && !is_real(a));
        }
        true
    });
    (only_a, only_b)
}

/// Whether the derivative of `primitive` is `f` at every point where both
/// have a value, and at enough of them.
pub(super) fn antiderivative(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    confirmed(c, f, x, primitive, DIRECTIONS)
}

/// Whether the derivative of the exact `primitive` differs from the exact `f`
/// at every real point, and at two at least: not a matter of branches, but
/// another function.
pub(crate) fn wrong_everywhere(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    let derivative = crate::diff::diff(primitive, x);
    if crate::build::take_pending_error().is_some() {
        return false;
    }
    let Ok(derivative) = derivative else {
        return false;
    };
    let wrong = |exactly: bool| {
        let (mut wrong, mut right) = (0, false);
        at_real_points(c, f, x, exactly, |value| {
            if let (Some(wanted), Some(v)) = (value(f), value(&derivative)) {
                right |= !far(v, wanted);
                wrong += 1;
            }
            !right
        });
        !right && wrong >= 2
    };
    // Large terms may cancel, which only `evalf` finds out.
    wrong(false) && wrong(true)
}

/// Whether `floats` is the value of the exact `e` to nearly all digits of a
/// double, for every choice of the symbols where both have a value.
pub(crate) fn same_value(c: &Context, e: &Expr, floats: &Expr) -> bool {
    let mut symbols: Vec<Expr> = c.free_symbols(e).into_iter().collect();
    symbols.extend(c.free_symbols(floats));
    symbols.sort_by_cached_key(crate::order::sort_key);
    symbols.dedup();
    let mut evaluated = Evaluated {
        known: ExprMap::default(),
        left: REAL_EVALUATIONS,
        exactly: true,
    };
    let directions = if symbols.is_empty() { 1 } else { DIRECTIONS };
    let mut same = 0;
    for direction in 0..directions {
        let mut at: ExprMap<Expr> = ExprMap::default();
        for (i, s) in symbols.iter().enumerate() {
            let Some(p) = parameter(s, i, direction) else {
                return false;
            };
            at.insert(s.clone(), number(c, p));
        }
        match (
            value(c, e, &at, &mut evaluated),
            value(c, floats, &at, &mut evaluated),
        ) {
            (Some(a), Some(b)) if (a - b).norm() > 1e-12 * a.norm() => return false,
            (Some(_), Some(_)) => same += 1,
            _ => (),
        }
    }
    same > directions / 2
}

/// [`antiderivative`] with fewer parameter values: for an answer that has
/// passed the whole check, at a special value of a parameter.
pub(super) fn still_antiderivative(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    confirmed(c, f, x, primitive, 2)
}

fn confirmed(c: &Context, f: &Expr, x: &Expr, primitive: &Expr, directions: usize) -> bool {
    let Ok(derivative) = crate::diff::diff(primitive, x) else {
        let _ = crate::build::take_pending_error();
        return false;
    };
    if crate::build::take_pending_error().is_some()
        || super::super::has_node(&derivative, |n| {
            matches!(
                n.node(),
                Node::Compound(
                    crate::expr::Compound::Derivative | crate::expr::Compound::Subs,
                    _
                )
            )
        })
    {
        return false;
    }
    if derivative == *f {
        return true;
    }
    let parameters = parameters_of(c, f, x);
    let directions = if parameters.is_empty() { 1 } else { directions };
    let (mut confirmed, mut open) = (0, 0);
    let mut evaluated = Evaluated {
        known: ExprMap::default(),
        left: EVALUATIONS,
        exactly: false,
    };
    for direction in 0..directions {
        let mut at: ExprMap<Expr> = ExprMap::default();
        for (i, s) in parameters.iter().enumerate() {
            let Some(p) = parameter(s, i, direction) else {
                return false;
            };
            at.insert(s.clone(), number(c, p));
        }
        for (i, p) in REAL.iter().chain(&COMPLEX).enumerate() {
            // Every point for positive parameters, half of them for others.
            if !allowed(x, p) || direction > 0 && (i + direction) % 2 == 0 {
                continue;
            }
            at.insert(x.clone(), number(c, *p));
            let Some(wanted) = value(c, f, &at, &mut evaluated) else {
                continue;
            };
            match value(c, &derivative, &at, &mut evaluated) {
                None => open += 1,
                Some(v) if !far(v, wanted) => confirmed += 1,
                Some(_) if on_cut(c, f, x, *p, &at, &mut evaluated) => (),
                Some(_) => {
                    // Large arguments and terms that cancel need more digits
                    // than a double has.
                    evaluated.exactly = true;
                    let wanted = value(c, f, &at, &mut evaluated);
                    let v = value(c, &derivative, &at, &mut evaluated);
                    evaluated.exactly = false;
                    match (v, wanted) {
                        (Some(v), Some(wanted)) if !far(v, wanted) => confirmed += 1,
                        _ => return false,
                    }
                }
            }
        }
    }
    confirmed >= CONFIRMATIONS && confirmed > open
}
