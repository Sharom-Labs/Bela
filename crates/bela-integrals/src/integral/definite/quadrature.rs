//! Double exponential quadrature in double precision: the check of a definite
//! integral that knows nothing about how it was found.
//!
//! Every half of the range has its singular point, if any, at `t = 0`, where
//! the nodes crowd. A value is given only when the integrand fades at each end
//! and halving the step doesn't change the sum, so a divergent integral, a
//! pole inside of the range, and a principal value have none.
use num_complex::Complex64;
use num_rational::BigRational;

#[allow(unused_imports)]
use crate::prelude::*;

use bela_polytools::prelude::PolyApiContext as _;

use crate::expr::{Context, Expr, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;

/// The relative change allowed between the last two steps.
const CLOSE: f64 = 1e-9;
/// The largest part of the sum that the last term may have at an end.
const FADED: f64 = 1e-11;
/// The largest `|s|` in `t = 1/(1 + exp(pi*sinh(s)))`: `t` is about 1e-60.
const REACH: f64 = 4.47;
/// The finest step is `1/2**LEVELS`.
const LEVELS: u32 = 6;
/// How many values one check may ask `evalf` for, for each of the two pieces of a
/// range, or the four of the whole line.
const EVALUATIONS: usize = 200;
/// Largest value `evalf` may leave unevaluated at a point.
const UNEVALUATED_NODES: usize = 64;
/// The precision in bits past which a value is given up.
const PRECISION: i64 = 256;

struct Values<'a> {
    c: &'a Context,
    /// The integrand on this half, a function of `t`.
    f: Expr,
    t: Expr,
    left: usize,
    known: ExprMap<Option<Complex64>>,
}

impl Values<'_> {
    fn at(&mut self, t: f64) -> Option<Complex64> {
        let at = self.c.number(Number::float(t)?);
        let c = self.c;
        let (left, known) = (&mut self.left, &mut self.known);
        let variable = self.t.clone();
        // Exact, for `evalf` to see what cancels.
        let exact = c.number(Number::from_big_rational(BigRational::from_float(t)?));
        let mut by_evalf = |e: &Expr| -> Option<Complex64> {
            let e = c.xreplace1(e, &variable, &exact);
            if let Some(z) = known.get(&e) {
                return *z;
            }
            *left = left.checked_sub(1)?;
            let (z, capped) = crate::build::evalf::with_precision_ceiling(PRECISION, || {
                crate::numeric::complex_value_evalf_bounded(c, &e, UNEVALUATED_NODES)
            });
            let failed = crate::build::take_pending_error().is_some();
            let z = z.filter(|z| !capped && !failed && z.re.is_finite() && z.im.is_finite());
            known.insert(e, z);
            z
        };
        crate::meijer::probe_float::value_at(&self.f, &[(self.t.clone(), at)], &mut by_evalf)
            .or_else(|| by_evalf(&self.f))
    }
}

/// The integral of `f` over `0 < t < 1`, and that of the absolute value.
fn unit(values: &mut Values<'_>) -> Option<(Complex64, f64)> {
    use std::f64::consts::PI;
    let mut sum = Complex64::new(0.0, 0.0);
    let mut size = 0.0;
    let mut before: Option<Complex64> = None;
    for level in 2..=LEVELS {
        let step = 0.5f64.powi(level as i32);
        let count = (REACH / step) as i64;
        // From the middle to each end, until the terms have faded.
        for side in [1, -1] {
            let mut faded = 0;
            let mut last = 0.0;
            for j in i64::from(side < 0)..=count {
                if level > 2 && j % 2 == 0 {
                    continue;
                }
                crate::interrupt::check_work().ok()?;
                let s = (side * j) as f64 * step;
                let u = (PI * s.sinh()).exp();
                let t = 1.0 / (1.0 + u);
                if t >= 1.0 {
                    break;
                }
                let term = values.at(t)? * (PI * s.cosh() * t * (u / (1.0 + u)));
                sum += term;
                last = term.norm();
                size += last;
                faded = if last <= 1e-20 * size { faded + 1 } else { 0 };
                if faded == 3 {
                    break;
                }
            }
            if faded < 3 && last > FADED * size {
                return None;
            }
        }
        let now = sum * step;
        if !now.re.is_finite() || !now.im.is_finite() {
            return None;
        }
        if before.is_some_and(|b| level >= 4 && (now - b).norm() <= CLOSE * size * step) {
            return Some((now, size * step));
        }
        before = Some(now);
    }
    None
}

/// The terms that sum number `level` of [`unit`] adds to those before, without
/// a look at whether the sums converge.
fn terms(values: &mut Values<'_>, level: u32) -> Option<(Complex64, f64)> {
    use std::f64::consts::PI;
    let step = 0.5f64.powi(level as i32);
    let count = (REACH / step) as i64;
    let mut sum = Complex64::new(0.0, 0.0);
    let mut size = 0.0;
    for j in -count..=count {
        if level > 2 && j % 2 == 0 {
            continue;
        }
        let s = j as f64 * step;
        let u = (PI * s.sinh()).exp();
        let t = 1.0 / (1.0 + u);
        let weight = PI * s.cosh() * t * (u / (1.0 + u));
        // Too small to matter, unless the integrand is large there.
        if t < 1.0 && weight > 1e-12 {
            let term = values.at(t)? * weight;
            sum += term;
            size += term.norm();
        }
    }
    Some((sum, size))
}

/// Whether one of the first sums is next to `value`: that is no accident, and
/// it is found much sooner than an integral.
pub(super) fn is_close(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    value: Complex64,
    relative: f64,
) -> bool {
    let (mut sum, mut size) = (Complex64::new(0.0, 0.0), 0.0);
    for level in 2..=3 {
        let summed = over_pieces(c, f, x, a, b, |values| {
            let (v, s) = terms(values, level)?;
            sum += v;
            size += s;
            Some(())
        });
        if summed.is_none() {
            return false;
        }
        let step = 0.5f64.powi(level as i32);
        if (value - sum * step).norm() <= relative * size * step {
            return true;
        }
    }
    false
}

/// `f` with the polynomials in `t` multiplied out: `1 - (1 - t)**2` has no
/// digits left for a small `t`.
fn without_cancellation(c: &Context, f: &Expr, t: &Expr) -> Expr {
    let mut map: ExprMap<Expr> = ExprMap::default();
    for e in crate::traverse::post_order(std::slice::from_ref(f)) {
        if matches!(e.node(), Node::Add(_))
            && crate::has(&e, t)
            && matches!(c.as_poly_opt(&e, std::slice::from_ref(t)), Ok(Some(_)))
        {
            let expanded = c.expand_(&e);
            if expanded != e {
                map.insert(e, expanded);
            }
        }
    }
    let _ = crate::build::take_pending_error();
    c.xreplace_one(f, &map)
}

/// The integral of `f` over `a < x < b`, with every symbol but `x` replaced
/// by numbers before, and that of its absolute value. `None` unless it converges
/// absolutely and fast.
pub(in crate::integral) fn integral(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Option<(Complex64, f64)> {
    let points = super::narrow::points(c, f, x, a, b)?;
    let mut total = (Complex64::default(), 0.0);
    let mut from = a;
    for to in points.iter().chain([b]) {
        let (part, size) = of_one_part(c, f, x, from, to)?;
        total.0 += part;
        total.1 += size;
        from = to;
    }
    Some(total)
}

/// [`integral`] where nothing between `a` and `b` is too narrow.
fn of_one_part(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<(Complex64, f64)> {
    let (mut total, mut size) = (Complex64::new(0.0, 0.0), 0.0);
    over_pieces(c, f, x, a, b, |values| {
        let (v, s) = unit(values)?;
        total += v;
        size += s;
        Some(())
    })?;
    Some((total, size))
}

/// `each` for the parts of `a < x < b`, mapped to `0 < t < 1`.
fn over_pieces(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
    mut each: impl FnMut(&mut Values<'_>) -> Option<()>,
) -> Option<()> {
    let infinite = |e: &Expr, s: Special| *e == c.special(s);
    let from_left = infinite(a, Special::NegativeInfinity);
    let to_right = infinite(b, Special::Infinity);
    let t = c
        .dummy(Some("t"), &[(crate::assume::Fact::Positive, true)], None)
        .ok()?;
    let one = c.one();
    let inverse = c.pow_(&t, &c.int(-1));
    let jacobian = c.pow_(&t, &c.int(-2));
    // x as a function of t in (0, 1) with its derivative's size.
    let mut pieces: Vec<(Expr, Expr)> = vec![];
    let tail = |from: &Expr, sign: i64| {
        // from + sign*(1/t - 1) for the far part, then from + sign*t.
        let sign = c.int(sign);
        [
            (
                c.add_(vec![from.clone(), c.mul_(vec![sign.clone(), t.clone()])]),
                one.clone(),
            ),
            (
                c.add_(vec![
                    from.clone(),
                    c.mul_(vec![sign.clone(), inverse.clone()]),
                ]),
                jacobian.clone(),
            ),
        ]
    };
    match (from_left, to_right) {
        (true, true) => {
            pieces.extend(tail(&c.zero(), 1));
            pieces.extend(tail(&c.zero(), -1));
        }
        (true, false) => pieces.extend(tail(b, -1)),
        (false, true) => pieces.extend(tail(a, 1)),
        (false, false) => {
            let half = c.div_(&c.sub_(b, a), &c.int(2));
            let step = c.mul_(vec![half.clone(), t.clone()]);
            pieces.push((c.add_(vec![a.clone(), step.clone()]), half.clone()));
            pieces.push((c.sub_(b, &step), half));
        }
    }
    let mut left = EVALUATIONS * pieces.len();
    for (at, slope) in pieces {
        let g = c.subs_(f, x, &at).ok()?;
        let mut values = Values {
            c,
            f: c.mul_(vec![without_cancellation(c, &g, &t), slope]),
            t: t.clone(),
            left,
            known: ExprMap::default(),
        };
        each(&mut values)?;
        left = values.left;
    }
    Some(())
}

/// Use the same singular points as evalf to put quadrature nodes on each
/// open subinterval, never across a singularity. Limit the total check work.
pub(super) fn split_integral(
    c: &Context,
    f: &Expr,
    x: &Expr,
    low: &Expr,
    high: &Expr,
    interior: &[Expr],
) -> Option<(Complex64, f64)> {
    if interior.len() > 8 {
        return None;
    }
    let mut total = (Complex64::default(), 0.0);
    let mut from = low;
    for to in interior.iter().chain(std::iter::once(high)) {
        if c.is_lt(from, to) != Some(true) {
            return None;
        }
        let (v, size) = integral(c, f, x, from, to)?;
        total.0 += v;
        total.1 += size;
        from = to;
    }
    Some(total)
}

/// Whether `value` is the integral to the accuracy of the quadrature.
pub(super) fn agrees(value: Complex64, (integral, size): (Complex64, f64)) -> bool {
    (value - integral).norm() <= 1e-8 * size
}
