//! The check of an antiderivative: its derivative against the integrand at
//! points on both sides of zero and in every quadrant, for parameters of both
//! signs and off the real line. The principal value of every function is
//! used, so an answer right on one branch only fails.
#[allow(unused_imports)]
use crate::prelude::*;
use num_complex::Complex64;
use std::cell::RefCell;

use crate::assume::facts;
use crate::expr::{Context, Expr, Node};
use crate::hash::ExprMap;

mod along_cuts;
mod everywhere;
mod regions;
mod segment;
mod slope;
mod steady;
mod thorough;
mod value;
pub(crate) use regions::simplest;
use value::{Evaluated, has_value, value};

/// The relative difference still taken for rounding.
const CLOSE: f64 = 1e-8;
/// At least this many points must confirm an answer.
const CONFIRMATIONS: usize = 4;
/// How many values one check may ask `evalf` for.
const EVALUATIONS: usize = 200;
/// And how many when it is only where on the real line an answer is real.
const REAL_EVALUATIONS: usize = 60;
/// The work `evalf` may do for all values of one check.
const VALUES: u64 = 1_500_000;
/// And for those of the second pass, which may need `elliptic_pi` in a dozen
/// regions.
const THOROUGH: u64 = 2_000_000;

/// And for finding out whether an answer keeps to one branch, for one choice
/// of the parameters.
const STEADY: u64 = 750_000;

/// And for comparing the values along cuts, for all choices together. It is on
/// top of what the rest of the check may take, which must not have less because
/// of a value that is slow.
pub(super) const CUTS: u64 = 500_000;

/// The work for the values of an answer by the rules.
#[derive(Clone, Copy, Debug)]
struct Work {
    values: u64,
    /// For those of the second pass, one for each region.
    regions: u64,
    cuts: u64,
    /// Whether the comparisons along cuts must not run out of work.
    to_end: bool,
}
const USUAL: Work = Work {
    values: VALUES,
    regions: THOROUGH,
    cuts: CUTS,
    to_end: false,
};
/// The Appell function and `hyper` along a cut need up to four times as much.
const LONG: Work = Work {
    values: 4 * VALUES,
    regions: 2 * THOROUGH,
    cuts: 16 * CUTS,
    to_end: true,
};
/// The work of a whole check with [`LONG`].
pub(super) const LONG_CHECK: u64 = 12_000_000;

/// And for points in the parts of the real line without any yet, on top of the
/// rest as well.
pub(super) const EVERYWHERE: u64 = 500_000;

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
/// Near the imaginary axis, where `x**4` has gone around zero, and with an
/// imaginary part of `exp(x)` below `-pi`. Values are large there, or have none:
/// such a point can only speak against an antiderivative.
const FAR_OUT: Point = (5, 7, 2);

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

/// The size of parameter number `k` with a known sign: the directions can't
/// differ in signs, so they do in the order and in the ratios of the sizes.
fn signed_size(k: i64, direction: usize) -> Point {
    match (direction, k % 2 == 0) {
        (0, _) => (9 + 4 * k, 0, 7),
        (1, _) => (41, 0, 5 + 6 * k),
        (2, true) => (5 + 2 * k, 0, 11),
        (2, false) => (23 + 4 * k, 0, 5),
        (3, true) => (25 + 4 * k, 0, 6),
        (3, false) => (3 + 2 * k, 0, 13),
        _ => (29, 0, 8 + 3 * k),
    }
}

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
            // Of a sign that is known, these are in another order.
            -3 - (3 * k) % 5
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
        return Some(signed_size(k, direction));
    }
    if known.negative() == Some(true) || known.nonpositive() == Some(true) {
        let (size, _, d) = signed_size(k, direction);
        return Some((-size, 0, d));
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

/// The value of parameter number `i` where it is part of an exponent: with the
/// same sign, but small, for large powers overflow and cancel. `None` where
/// its assumptions ask for something else.
fn as_exponent(s: &Expr, i: usize, direction: usize) -> Option<Point> {
    if facts(s).integer() == Some(true) {
        return None;
    }
    let k = i as i64;
    let (re, im, d) = parameter(s, i, direction)?;
    match (im, re > 0) {
        (0, true) => Some((3 + 4 * k, 0, 17)),
        (0, false) => Some((-(7 + 5 * k), 0, 23)),
        _ => Some((re, im, 3 * d)),
    }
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

/// Whether the two differ, next to their size however small they are.
fn far(a: Complex64, b: Complex64) -> bool {
    (a - b).norm() > CLOSE * a.norm().max(b.norm())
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

thread_local! {
    /// The variable of the definite integral for which an antiderivative is
    /// looked for, and its limits.
    static RANGE: RefCell<Option<[Expr; 3]>> = const { RefCell::new(None) };
}

/// The range that [`within_range`] has set, for another thread.
pub(crate) fn range() -> Option<[Expr; 3]> {
    RANGE.with_borrow(Clone::clone)
}

pub(crate) fn set_range(range: Option<[Expr; 3]>) {
    RANGE.set(range);
}

/// Run `f`, which looks for an antiderivative to be used in the `range` only.
/// Outside of it, the answer may belong to either side of a cut.
pub(crate) fn within_range<T>(range: Option<[Expr; 3]>, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<[Expr; 3]>);
    impl Drop for Restore {
        fn drop(&mut self) {
            RANGE.set(self.0.take());
        }
    }
    let _restore = Restore(RANGE.replace(range));
    f()
}

/// Whether the value of `x` in `at` is outside of the range of integration.
fn outside(c: &Context, x: &Expr, at: &ExprMap<Expr>) -> bool {
    let (Some([variable, a, b]), Some(p)) = (range(), at.get(x)) else {
        return false;
    };
    let below = |e: &Expr| c.is_lt(p, e) == Some(true);
    let above = |e: &Expr| c.is_lt(e, p) == Some(true);
    variable == *x && (below(&a) && below(&b) || above(&a) && above(&b))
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
    let mut evaluated = Evaluated::new(REAL_EVALUATIONS, VALUES, value::PRECISION);
    evaluated.exactly = exactly;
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
pub(crate) fn antiderivative(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    confirmed(c, f, x, primitive, DIRECTIONS, None, 0.0) == Checked::Right
}

/// What the check of an antiderivative says.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Checked {
    Right,
    /// It is wrong, or its values can't be found.
    Refused,
    /// Nothing speaks against it, but its values took too much work.
    Unfinished,
}

/// [`antiderivative`], with the same answer for one that isn't finished.
pub(super) fn checked(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> Checked {
    if antiderivative(c, f, x, primitive) {
        Checked::Right
    } else {
        Checked::Refused
    }
}

/// [`antiderivative`] for an indefinite integral found by rules from start to
/// end: where a few values take too much work, others in the same parts of
/// the real line may stand for them ([`thorough`]).
pub(super) fn antiderivative_by_rules(
    c: &Context,
    f: &Expr,
    x: &Expr,
    primitive: &Expr,
) -> Checked {
    confirmed(c, f, x, primitive, DIRECTIONS, Some(USUAL), 0.0)
}

/// The same with more work, for an antiderivative that [`Checked::Unfinished`]
/// is said of. Here the comparisons along cuts have to come to an end too:
/// otherwise the work would run out just before a jump is found.
pub(super) fn antiderivative_by_long_check(
    c: &Context,
    f: &Expr,
    x: &Expr,
    primitive: &Expr,
) -> bool {
    confirmed(c, f, x, primitive, DIRECTIONS, Some(LONG), 0.0) == Checked::Right
}

/// [`antiderivative`] for a right answer with its numbers rounded to Floats:
/// whether they have enough digits for the terms that cancel. A value below 1
/// can't be more accurate than such terms, and is compared as if it were 1.
pub(super) fn rounded_antiderivative(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    confirmed(c, f, x, primitive, DIRECTIONS, None, 1.0) == Checked::Right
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

/// Whether the derivative of `primitive` is shown to differ from `f` at some
/// point, for positive parameters. The other methods follow SymPy, which takes
/// `log(x**2)` for `2*log(x)` and `sqrt(x**2)` for `x` in places, and is right
/// near the positive real axis only.
pub(crate) fn disproved(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    let derivative = crate::diff::diff(primitive, x);
    if crate::build::take_pending_error().is_some() {
        return false;
    }
    let Ok(derivative) = derivative else {
        return false;
    };
    if derivative == *f {
        return false;
    }
    let [derivative, primitive] = &[&derivative, primitive].map(|e| without_turns(c, e));
    let mut at: ExprMap<Expr> = ExprMap::default();
    for (i, s) in parameters_of(c, f, x).iter().enumerate() {
        let Some(p) = parameter(s, i, 0) else {
            return false;
        };
        at.insert(s.clone(), number(c, p));
    }
    let check = Check {
        c,
        f,
        x,
        derivative,
        primitive,
        least: 0.0,
        precision: value::PRECISION,
    };
    // Those where such an answer is most likely wrong come first.
    let mut points: Vec<&Point> = COMPLEX.iter().chain([&FAR_OUT]).chain(&REAL).collect();
    points.sort_by_key(|p| (p.0 > 0, p.1 == 0));
    points.into_iter().filter(|p| allowed(x, p)).any(|p| {
        // Of its own for each point: a long answer may use all of one.
        let mut evaluated = Evaluated::new(REAL_EVALUATIONS, VALUES, value::PRECISION);
        check.at(*p, &mut at, &mut evaluated) == Verdict::Differs
    })
}

/// Whether the derivative of `primitive` differs from `f` at some real point, also
/// where `f` is on a cut and the derivative is right on both sides of it, as
/// `log(2) - log(x)` is for `log(2/x)` and `x < 0`.
pub(super) fn wrong_on_the_line(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    let derivative = derivative(c, primitive, x);
    let failed = crate::build::take_pending_error().is_some();
    let Some(derivative) = derivative.ok().filter(|_| !failed) else {
        return true;
    };
    let [derivative, primitive] = &[&derivative, primitive].map(|e| without_turns(c, e));
    let check = Check {
        c,
        f,
        x,
        derivative,
        primitive,
        least: 0.0,
        precision: value::PRECISION,
    };
    let parameters = parameters_of(c, f, x);
    let directions = if parameters.is_empty() {
        1
    } else {
        REAL_DIRECTIONS
    };
    let mut evaluated = Evaluated::new(EVALUATIONS, VALUES, value::PRECISION);
    (0..directions).any(|direction| {
        let mut at: ExprMap<Expr> = ExprMap::default();
        for (i, s) in parameters.iter().enumerate() {
            let Some(p) = parameter(s, i, direction) else {
                return true;
            };
            at.insert(s.clone(), number(c, p));
        }
        REAL.iter()
            .filter(|p| allowed(x, p))
            .any(|p| check.at(*p, &mut at, &mut evaluated) == Verdict::Differs)
    })
}

/// Whether `primitive` has a `Piecewise` without a last resort, or a piece that
/// is `nan`, and is undefined at a real point where `f` has a value, for
/// positive parameters.
pub(super) fn undefined_somewhere(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    let partial = super::super::has_node(primitive, |n| match n.node() {
        Node::Special(crate::expr::Special::NaN) => true,
        Node::Func(crate::expr::Func::Piecewise, pairs) => !pairs.last().is_some_and(|pair| {
            matches!(
                pair.args()[1].node(),
                Node::Special(crate::expr::Special::True)
            )
        }),
        _ => false,
    });
    if !partial {
        return false;
    }
    let mut at: ExprMap<Expr> = ExprMap::default();
    for (i, s) in parameters_of(c, f, x).iter().enumerate() {
        let Some(p) = parameter(s, i, 0) else {
            return false;
        };
        at.insert(s.clone(), number(c, p));
    }
    let mut evaluated = Evaluated::new(REAL_EVALUATIONS, VALUES, value::PRECISION);
    REAL.iter().filter(|p| allowed(x, p)).any(|p| {
        at.insert(x.clone(), number(c, *p));
        let values: Vec<_> = at.iter().map(|(s, v)| (s.clone(), v.clone())).collect();
        let there = c.subs_dict(primitive, &values);
        let _ = crate::build::take_pending_error();
        there.is_ok_and(|e| super::super::undefined(&e))
            && value(c, f, &at, &mut evaluated).is_some()
    })
}

/// The work that [`disproved`] may take.
pub(super) const DISPROOF: u64 = (REAL.len() + COMPLEX.len() + 1) as u64 * VALUES;

/// Whether `floats` is the value of the exact `e` to nearly all digits of a
/// double, for every choice of the symbols where both have a value.
pub(crate) fn same_value(c: &Context, e: &Expr, floats: &Expr) -> bool {
    let mut symbols: Vec<Expr> = c.free_symbols(e).into_iter().collect();
    symbols.extend(c.free_symbols(floats));
    symbols.sort_by_cached_key(crate::order::sort_key);
    symbols.dedup();
    let mut evaluated = Evaluated::new(REAL_EVALUATIONS, VALUES, value::PRECISION);
    evaluated.exactly = true;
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
    confirmed(c, f, x, primitive, 2, None, 0.0) == Checked::Right
}

/// `thorough` is the work of the passes, `None` where only the first one may
/// decide; values smaller than `least` are compared as if they
/// had that size.
fn confirmed(
    c: &Context,
    f: &Expr,
    x: &Expr,
    primitive: &Expr,
    directions: usize,
    thorough: Option<Work>,
    least: f64,
) -> Checked {
    let with = |precision| {
        let limits = (thorough, precision);
        outcome(c, f, x, primitive, directions, limits, least)
    };
    match with(value::PRECISION) {
        Outcome::Right => Checked::Right,
        Outcome::Refused => Checked::Refused,
        Outcome::Unfinished => Checked::Unfinished,
        // Not from the start: such values leave less work for the others.
        Outcome::Imprecise if with(value::HIGHER_PRECISION) == Outcome::Right => Checked::Right,
        Outcome::Imprecise => Checked::Refused,
    }
}

/// What the whole check says about an antiderivative.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Outcome {
    Right,
    Refused,
    /// It agrees wherever its values don't take too much work.
    Unfinished,
    /// It agrees at some point and nothing speaks against it, but it stays open,
    /// and some values need more precision.
    Imprecise,
}

fn outcome(
    c: &Context,
    f: &Expr,
    x: &Expr,
    primitive: &Expr,
    directions: usize,
    (thorough, precision): (Option<Work>, i64),
    least: f64,
) -> Outcome {
    let Ok(derivative) = derivative(c, primitive, x) else {
        let _ = crate::build::take_pending_error();
        return Outcome::Refused;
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
        return Outcome::Refused;
    }
    if derivative == *f {
        return Outcome::Right;
    }
    let [derivative, primitive] = &[&derivative, primitive].map(|e| without_turns(c, e));
    let parameters = parameters_of(c, f, x);
    let directions = if parameters.is_empty() { 1 } else { directions };
    let mut evaluated = Evaluated::new(
        EVALUATIONS,
        thorough.map_or(VALUES, |t| t.values),
        precision,
    );
    let exponents: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(f))
        .iter()
        .filter_map(|n| match n.node() {
            Node::Pow([base, exponent]) if crate::has(base, x) => Some(c.free_symbols(exponent)),
            _ => None,
        })
        .flatten()
        .collect();
    let mut choices = vec![];
    for direction in 0..directions {
        let mut at: ExprMap<Expr> = ExprMap::default();
        for (i, s) in parameters.iter().enumerate() {
            let Some(p) = parameter(s, i, direction) else {
                return Outcome::Refused;
            };
            let p = if exponents.contains(s) {
                as_exponent(s, i, direction).unwrap_or(p)
            } else {
                p
            };
            at.insert(s.clone(), number(c, p));
        }
        choices.push(at);
    }
    // Every choice of the parameters at one point before the next point, real
    // and complex points in turn, so that the first few are a fair sample.
    let points = REAL.iter().chain(&COMPLEX).enumerate();
    let mut points: Vec<(usize, &Point)> = points.filter(|(_, p)| allowed(x, p)).collect();
    points.sort_by_key(|(i, _)| match i.checked_sub(REAL.len()) {
        Some(complex) => 2 * complex + 1,
        None => 2 * i,
    });
    let check = Check {
        c,
        f,
        x,
        derivative,
        primitive,
        least,
        precision,
    };
    // `open` are the points without a value, `without` those of each choice where
    // more digits wouldn't help.
    let (mut open, mut without) = (0, vec![0; choices.len()]);
    let (mut imprecise, mut expensive) = (false, false);
    let mut agreed: Vec<(usize, Point)> = vec![];
    for (i, p) in points {
        for (direction, at) in choices.iter_mut().enumerate() {
            // Every point for positive parameters, half of them for others.
            if direction > 0 && (i + direction) % 2 == 0 {
                continue;
            }
            evaluated.imprecise = false;
            let verdict = check.at(*p, at, &mut evaluated);
            imprecise |= evaluated.imprecise;
            match verdict {
                Verdict::Agrees => agreed.push((direction, *p)),
                Verdict::Differs => return Outcome::Refused,
                Verdict::Expensive if thorough.is_none() => {
                    return open_after(imprecise && !agreed.is_empty());
                }
                Verdict::Expensive => expensive = true,
                Verdict::NoValue => {
                    open += 1;
                    without[direction] += usize::from(!evaluated.imprecise);
                }
                Verdict::Skipped => (),
            }
        }
    }
    // No value for one whole choice of the parameters is not a matter of luck.
    let never =
        |(k, n): (usize, &usize)| *n > 0 && !agreed.iter().any(|(direction, _)| *direction == k);
    if without.iter().enumerate().any(never) {
        return open_after(imprecise && !agreed.is_empty());
    }
    let mut unfinished = false;
    let right = if expensive {
        open == 0
            && thorough.is_some_and(|work| {
                let covered = thorough::covered(&check, &mut choices, &mut agreed, work.regions);
                imprecise |= covered == Outcome::Imprecise;
                unfinished = covered == Outcome::Unfinished;
                covered == Outcome::Right
            })
    } else {
        agreed.len() >= CONFIRMATIONS && agreed.len() > open
    };
    if unfinished && !imprecise {
        return Outcome::Unfinished;
    }
    if !right {
        return open_after(imprecise && !agreed.is_empty());
    }
    if allowed(x, &FAR_OUT)
        && check.at(FAR_OUT, &mut choices[0], &mut evaluated) == Verdict::Differs
    {
        return Outcome::Refused;
    }
    choices.truncate(REAL_DIRECTIONS);
    // At a special value of a parameter, the answer for all others has passed.
    if directions < DIRECTIONS && !parameters.is_empty()
        || everywhere::nothing_speaks_against(&check, &mut choices, &agreed, EVERYWHERE)
            && steady::keeps_to_one_branch(&check, &mut choices, STEADY, expensive)
            && thorough.is_none_or(|work| {
                along_cuts::values_follow_the_integral(&check, &mut choices, work.cuts, work.to_end)
            })
    {
        Outcome::Right
    } else {
        Outcome::Refused
    }
}

/// The derivative of `e`. That of a sum over the roots of a polynomial stays
/// one: without them it takes long to find for a high degree, and it is only
/// needed at some points.
fn derivative(c: &Context, e: &Expr, x: &Expr) -> crate::Result<Expr> {
    use bela_polytools::prelude::*;
    let functions = super::doubles::functions(e);
    let special = !functions.is_empty();
    let sums = functions.into_iter();
    let sums = sums.filter_map(|n| Some((n.clone(), super::doubles::root_sum::parts(&n)?)));
    let mut placeholders: ExprMap<Expr> = ExprMap::default();
    let mut back: ExprMap<Expr> = ExprMap::default();
    let mut slopes = vec![];
    for (sum, parts) in sums {
        if crate::has(&sum.args()[0], x) {
            return crate::diff::diff(e, x);
        }
        let placeholder = c.dummy(Some("s"), &[], None)?;
        placeholders.insert(sum.clone(), placeholder.clone());
        let slope = crate::diff::diff(&parts.body, x)?;
        let args = sum.args();
        let polynomial = c.poly_new(&args[0], std::slice::from_ref(&args[2]), None)?;
        let slope = c.rootsum_raw(&polynomial, &c.lambda1(&parts.variable, &slope)?);
        slopes.push((placeholder.clone(), slope));
        back.insert(placeholder, sum);
    }
    if slopes.is_empty() {
        // Whatever goes wrong there, the usual derivative may still be found.
        let slope = special.then(|| slope::slope(c, e, x));
        let failed = crate::build::take_pending_error().is_some();
        if let Some(Ok(slope)) = slope
            && !failed
        {
            return Ok(slope);
        }
        return crate::diff::diff(e, x);
    }
    let around = c.xreplace_one(e, &placeholders);
    let mut terms = vec![crate::diff::diff(&around, x)?];
    for (placeholder, slope) in slopes {
        terms.push(c.mul_(vec![crate::diff::diff(&around, &placeholder)?, slope]));
    }
    Ok(c.xreplace_one(&c.add_(terms), &back))
}

fn open_after(imprecise: bool) -> Outcome {
    if imprecise {
        Outcome::Imprecise
    } else {
        Outcome::Refused
    }
}

/// `e` with `sqrt(1 - u**2) + I*u` for `exp(I*asin(u))`, and the same for its
/// integer powers. Past 1 the arcsine is on its cut, and the exponential is a
/// multiple of `I`, which its own form doesn't tell and only a long proof does.
fn without_turns(c: &Context, e: &Expr) -> Expr {
    let mut plain: ExprMap<Expr> = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let Node::Func(crate::expr::Func::Exp, a) = n.node() else {
            continue;
        };
        let Some((u, angle)) = a[0].args().iter().find_map(|e| match e.node() {
            Node::Func(crate::expr::Func::Asin, u) => Some((u[0].clone(), e.clone())),
            _ => None,
        }) else {
            continue;
        };
        let i = c.imaginary_unit();
        let times = c.div_(&a[0], &c.mul_(vec![i.clone(), angle]));
        let Some(k) = times.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
            continue;
        };
        let square = c.pow_(&u, &c.int(2));
        let root = c.pow_(&c.sub_(&c.one(), &square), &c.half());
        let turned = c.mul_(vec![c.int(k.signum()), i, u]);
        let turned = c.add_(vec![root, turned]);
        plain.insert(n.clone(), c.pow_(&turned, &c.int(k.abs())));
    }
    if plain.is_empty() {
        return e.clone();
    }
    c.xreplace_one(e, &plain)
}

/// What one point says about an antiderivative.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Verdict {
    Agrees,
    Differs,
    /// The derivative has no value where the integrand has one.
    NoValue,
    /// A value takes too much work.
    Expensive,
    /// The integrand has no value there, or two at a cut.
    Skipped,
}

struct Check<'a> {
    c: &'a Context,
    f: &'a Expr,
    x: &'a Expr,
    derivative: &'a Expr,
    primitive: &'a Expr,
    least: f64,
    /// Past this precision in bits, `evalf` gives a value up.
    precision: i64,
}

impl Check<'_> {
    fn far(&self, a: Complex64, b: Complex64) -> bool {
        far(a, b) && (a - b).norm() > CLOSE * self.least
    }

    /// Where the integrand jumps at `p`, its value there belongs to one side
    /// of a cut only, and that of the derivative maybe to the other: compare
    /// them close to `p` on both sides. `None` where it doesn't jump.
    fn beside_a_cut(
        &self,
        p: Point,
        at: &ExprMap<Expr>,
        evaluated: &mut Evaluated,
    ) -> Option<Verdict> {
        let Check { c, f, x, .. } = *self;
        let on_line = at;
        let mut at = at.clone();
        let [above, below] = [1i64, -1].map(|sign| {
            let shift = c.rat(sign.into(), 10_000_000.into());
            let shift = c.mul_(vec![shift, c.imaginary_unit()]);
            at.insert(x.clone(), c.add_(vec![number(c, p), shift]));
            at.clone()
        });
        let (u, l) = (
            value(c, f, &above, evaluated)?,
            value(c, f, &below, evaluated)?,
        );
        if (u - l).norm() <= 1e-3 * u.norm().max(l.norm()) {
            return None;
        }
        let found = [above, below].map(|at| value(c, self.derivative, &at, evaluated));
        let steady = matches!(found, [Some(v), Some(w)]
            if (v - w).norm() <= 1e-3 * v.norm().max(w.norm()));
        let agrees =
            [(found[0], u), (found[1], l)].map(|(v, wanted)| v.map(|v| !self.far(v, wanted)));
        Some(match agrees {
            // Right on both sides, it has to be right on the cut as well:
            // `log(2/x)` is not `log(2) - log(x)` for any `x < 0`. The formula
            // for its derivative doesn't tell: rounding may decide on which side
            // that is.
            [Some(true), Some(true)] => match segment::follows(self, p, on_line, evaluated) {
                Some(true) => Verdict::Agrees,
                Some(false) => Verdict::Differs,
                None => Verdict::Skipped,
            },
            // An answer for real `x` may be right on the line only.
            [Some(false), Some(false)] if facts(x).real() != Some(true) => Verdict::Differs,
            // There is no other side for a real `x`: only the values on the line
            // count. The formula for a derivative with a jump may be that beside
            // it, but the differences of the answer aren't.
            [Some(_), Some(_)]
                if facts(x).real() == Some(true)
                    && !outside(c, x, on_line)
                    && (steady || segment::disagrees(self, p, on_line, evaluated)) =>
            {
                Verdict::Differs
            }
            _ => Verdict::Skipped,
        })
    }

    /// Compare the derivative and the integrand at `p`, with the parameters
    /// `at`.
    fn at(&self, p: Point, at: &mut ExprMap<Expr>, evaluated: &mut Evaluated) -> Verdict {
        let Check { c, f, x, .. } = *self;
        at.insert(x.clone(), number(c, p));
        evaluated.expensive = false;
        let Some(wanted) = value(c, f, at, evaluated) else {
            return if evaluated.expensive {
                Verdict::Expensive
            } else {
                Verdict::Skipped
            };
        };
        evaluated.cheaply = true;
        let cheap = value(c, self.derivative, at, evaluated);
        evaluated.cheaply = false;
        if cheap.is_none() && segment::agrees(self, p, at, evaluated) {
            return Verdict::Agrees;
        }
        evaluated.expensive = false;
        let Some(v) = cheap.or_else(|| value(c, self.derivative, at, evaluated)) else {
            // `evalf` gives up on some values that exist.
            return if evaluated.expensive || has_value(c, self.derivative, at, evaluated) {
                Verdict::Expensive
            } else {
                Verdict::NoValue
            };
        };
        if wanted.norm() == 0.0 && v.norm() <= CLOSE {
            // Any multiple of the answer would agree here.
            return Verdict::Skipped;
        }
        if !self.far(v, wanted) {
            return Verdict::Agrees;
        }
        if let Some(verdict) = self.beside_a_cut(p, at, evaluated) {
            return verdict;
        }
        // Large arguments and terms that cancel need more digits than a
        // double has.
        evaluated.exactly = true;
        evaluated.expensive = false;
        let wanted = value(c, f, at, evaluated);
        let v = value(c, self.derivative, at, evaluated);
        evaluated.exactly = false;
        match (v, wanted) {
            (Some(v), Some(wanted)) if !self.far(v, wanted) => Verdict::Agrees,
            (Some(_), Some(_)) => Verdict::Differs,
            _ if evaluated.expensive => Verdict::Expensive,
            _ => Verdict::Differs,
        }
    }
}

#[cfg(test)]
mod tests;
