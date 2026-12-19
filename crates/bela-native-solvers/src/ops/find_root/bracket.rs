//! A fast interpolant proposes points; only the ball evaluator can move an endpoint.
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use bela_ball::{Ball, Dyadic};
use bela_ball_eval::{MAX_PRECISION, Sign, ball_sign, evaluate_bound_at};
use bela_core::{Context, Error, Expr, Func, Node, Number, Result, Special};

const BITS: u32 = 192;
const MAX_NODES: usize = 256;
const MAX_CONTINUITY_BOXES: usize = 256;
const MAX_CONTINUITY_DEPTH: usize = 20;
const WORK_LIMIT: &str = "cannot certify root enclosure: work budget reached (budget=)";
const NO_SIGNED_POINT: &str =
    "cannot certify root enclosure: insufficient precision for another signed point";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Chandrupatla,
    Itp,
}

pub(super) enum Outcome {
    Root(Enclosure),
    /// The function is continuous on the interval, but its endpoint signs
    /// do not prove a root: the caller tries interval Newton instead.
    NoSignChange {
        lo: Dyadic,
        hi: Dyadic,
    },
    /// The search stopped before reaching the tolerance; `interval` still
    /// holds a proven sign change (the best enclosure found).
    Partial {
        message: &'static str,
        interval: Ball,
    },
}

pub(super) struct Enclosure {
    pub interval: Ball,
    pub residual: Dyadic,
    pub iterations: usize,
}

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

// "Couldn't do it" failures are `NoConvergence`; the operation raises them
// as `SolutionNotFound`.
fn continuity(message: impl std::fmt::Display) -> Error {
    Error::NoConvergence(format!(
        "cannot establish continuity on the interval: {message}"
    ))
}

fn enclosure_error(error: impl std::fmt::Display) -> Error {
    Error::NoConvergence(format!("cannot certify root enclosure: {error}"))
}

// Symbolic domain audit. For meromorphic heads / negative powers, identify
// the exact zero equation whose solutions would be poles. Other domain
// constraints (log, inverse trig, fractional powers) are checked by the
// ball kernel itself. Do not accept discontinuous heads merely because a
// particular interval evaluation happened to give a finite value.
pub(super) fn possible_poles(
    ctx: &Context,
    f: &Expr,
    x: &Expr,
) -> Result<Vec<(Expr, &'static str)>> {
    let mut pending = vec![f];
    let mut seen = HashSet::new();
    let mut poles = vec![];
    while let Some(e) = pending.pop() {
        if !seen.insert(e) {
            continue;
        }
        if seen.len() + pending.len() + e.args().len() > MAX_NODES {
            return Err(continuity("expression exceeds the node budget"));
        }
        match e.node() {
            Node::Symbol(_) if e == x => (),
            Node::Number(_) | Node::Special(Special::Pi | Special::E | Special::EulerGamma) => (),
            Node::Add(_) | Node::Mul(_) => (),
            Node::Pow([base, exp]) => {
                if let Some(Number::Integer(n)) = exp.as_number() {
                    if n.is_negative() {
                        poles.push((base.clone(), "zero denominator"));
                    }
                }
            }
            Node::Func(fun, args) if args.len() == 1 => {
                let (denominator, label) = match fun {
                    Func::Exp
                    | Func::Log
                    | Func::Sin
                    | Func::Cos
                    | Func::Asin
                    | Func::Acos
                    | Func::Atan
                    | Func::Abs
                    | Func::Sinh
                    | Func::Cosh
                    | Func::Tanh
                    | Func::Sech => {
                        pending.extend(e.args());
                        continue;
                    }
                    Func::Tan | Func::Sec => (Func::Cos, "pole at a zero of cosine"),
                    Func::Cot | Func::Csc => (Func::Sin, "pole at a zero of sine"),
                    Func::Coth | Func::Csch => (Func::Sinh, "pole at a zero of sinh"),
                    _ => return Err(continuity(format!("unsupported function {fun:?}"))),
                };
                poles.push((ctx.func_(denominator, args.to_vec()), label));
            }
            _ => return Err(continuity("unsupported expression or unbound symbol")),
        }
        pending.extend(e.args());
    }
    Ok(poles)
}

pub(super) fn eval(f: &Expr, x: &Expr, at: &Ball, bits: u32) -> bela_ball_eval::Result<Ball> {
    evaluate_bound_at(f, &HashMap::from([(x.clone(), at.clone())]), bits)
}

pub(super) fn continuous(
    f: &Expr,
    x: &Expr,
    initial: Ball,
    poles: &[(Expr, &'static str)],
) -> Result<()> {
    let mut todo = vec![(initial, 0)];
    let mut boxes = 0;
    while let Some((span, depth)) = todo.pop() {
        boxes += 1;
        let try_box = || -> std::result::Result<(), String> {
            for (denominator, reason) in poles {
                let value = eval(denominator, x, &span, BITS).map_err(|e| e.to_string())?;
                if ball_sign(&value).map_err(|e| e.to_string())? == Sign::Unknown {
                    return Err((*reason).into());
                }
            }
            eval(f, x, &span, BITS).map_err(|e| e.to_string())?;
            Ok(())
        };
        let Err(obstacle) = try_box() else { continue };
        if depth == MAX_CONTINUITY_DEPTH || boxes >= MAX_CONTINUITY_BOXES || span.is_exact() {
            return Err(continuity(obstacle));
        }
        let (lo, hi) = span.bounds().map_err(continuity)?;
        let middle = span.midpoint().clone();
        todo.push((
            Ball::from_bounds(middle.clone(), hi).map_err(continuity)?,
            depth + 1,
        ));
        todo.push((
            Ball::from_bounds(lo, middle).map_err(continuity)?,
            depth + 1,
        ));
    }
    Ok(())
}

fn dyadic(x: f64) -> Dyadic {
    Dyadic::from_f64(x).expect("finite candidate")
}

// Start at a representable point inside the supplied bracket. A rational
// endpoint is covered by the outward ball in the continuity check, even
// though candidates must remain inside the inward-rounded search interval.
fn inward(endpoint: &Dyadic, lower: bool) -> Result<f64> {
    let mut value = endpoint.round_f64();
    if value.is_finite() {
        let relation = dyadic(value).compare(endpoint).map_err(enclosure_error)?;
        if lower && relation == Ordering::Less {
            value = value.next_up();
        } else if !lower && relation == Ordering::Greater {
            value = value.next_down();
        }
    }
    if !value.is_finite() {
        return Err(invalid("bracket endpoints must fit finite binary64"));
    }
    Ok(value)
}

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    sign: Sign,
    approximation: f64,
}

fn sample(f: &Expr, x: &Expr, candidate: f64) -> Result<Point> {
    // Near a zero, retry rounding at higher precision. An unknown sign is
    // never rounded to a guessed sign, even when interpolation needs one.
    let point = Ball::exact(dyadic(candidate));
    for bits in [64, BITS, 384] {
        let value = eval(f, x, &point, bits).map_err(enclosure_error)?;
        let sign = ball_sign(&value).map_err(enclosure_error)?;
        if sign != Sign::Unknown || (value.is_exact() && value.midpoint().is_zero()) {
            return Ok(Point {
                x: candidate,
                sign,
                approximation: value.midpoint().round_f64(),
            });
        }
    }
    Ok(Point {
        x: candidate,
        sign: Sign::Unknown,
        approximation: 0.0,
    })
}

fn opposite(a: Sign, b: Sign) -> bool {
    matches!(
        (a, b),
        (Sign::Positive, Sign::Negative) | (Sign::Negative, Sign::Positive)
    )
}

// Chandrupatla admits inverse quadratic interpolation only in the region in
// which the divided differences support it; otherwise take a bisection.
// Here `a` is the latest point, `b` the opposite sign, and `c` the discarded
// point. The Lagrange formula is written in fractions of the current span.
fn chandrupatla(a: Point, b: Point, c: Point, stop: f64) -> f64 {
    let xi = (a.x - b.x) / (c.x - b.x);
    let u = a.approximation;
    let v = b.approximation;
    let w = c.approximation;
    let phi = (u - v) / (w - v);
    let t = if 1.0 - (1.0 - xi).sqrt() < phi && phi < xi.sqrt() {
        (u / (u - v)) * (w / (w - v)) + ((c.x - a.x) / (b.x - a.x)) * (u / (w - u)) * (v / (w - v))
    } else {
        0.5
    };
    let guard = (0.5 * stop / (b.x - a.x).abs()).min(0.5);
    a.x + (b.x - a.x) * t.clamp(guard, 1.0 - guard)
}

// Interpolate–truncate–project. kappa2=2, kappa1=0.2/initial_width
// (scale invariant), n0=0 (the bisection iteration bound in exact arithmetic).
fn itp(left: Point, right: Point, initial_width: f64, radius_limit: f64) -> f64 {
    let mid = left.x.midpoint(right.x);
    let width = right.x - left.x;
    let a = left.approximation.abs();
    let b = right.approximation.abs();
    let scale = a.max(b);
    let a = a / scale;
    let b = b / scale;
    let interpolated = left.x + width * (a / (a + b));
    let direction = mid - interpolated;
    let delta = 0.2 * width * (width / initial_width);
    let r = (radius_limit - width * 0.5).max(0.0);
    mid - direction.signum() * (direction.abs() - delta).max(0.0).min(r)
}

pub(super) fn solve(
    ctx: &Context,
    f: &Expr,
    x: &Expr,
    endpoints: [&Ball; 2],
    tol: f64,
    max_steps: usize,
    method: Method,
) -> Result<Outcome> {
    let (outer_lo, inner_lo) = endpoints[0].bounds().map_err(enclosure_error)?;
    let (inner_hi, outer_hi) = endpoints[1].bounds().map_err(enclosure_error)?;
    let lo = inward(&inner_lo, true)?;
    let hi = inward(&inner_hi, false)?;
    let initial_width = hi - lo;
    if !(initial_width.is_finite() && initial_width > 0.0) {
        return Err(invalid(
            "bracket needs distinct increasing finite endpoints",
        ));
    }
    let poles = possible_poles(ctx, f, x)?;
    continuous(
        f,
        x,
        Ball::from_bounds(outer_lo, outer_hi).map_err(continuity)?,
        &poles,
    )?;
    let mut a = sample(f, x, lo)?;
    let mut b = sample(f, x, hi)?;
    if !opposite(a.sign, b.sign) {
        return Ok(Outcome::NoSignChange {
            lo: inner_lo,
            hi: inner_hi,
        });
    }
    let mut previous = None;
    let mut radius_limit = tol * 0.5;
    // Smallest power-of-two multiple of eps that covers the initial radius.
    // Scaling directly avoids a rounded log2 at an exact bisection boundary.
    if matches!(method, Method::Itp) {
        if radius_limit == 0.0 {
            radius_limit = initial_width * 0.5;
        } else {
            while radius_limit < initial_width * 0.5 {
                radius_limit *= 2.0;
            }
        }
    }
    let tol_exact = dyadic(tol);
    for iterations in 0..=max_steps {
        let (left, right) = if a.x < b.x { (a, b) } else { (b, a) };
        let width = right.x - left.x;
        let span = Ball::from_bounds(dyadic(left.x), dyadic(right.x)).map_err(enclosure_error)?;
        let doubled_radius = Dyadic::new(
            span.radius().coefficient().clone(),
            span.radius().exponent() + 1,
        )
        .map_err(enclosure_error)?;
        if doubled_radius
            .compare(&tol_exact)
            .map_err(enclosure_error)?
            != Ordering::Greater
        {
            // Independently recheck signs at the exact endpoints and enclose
            // the residual on the returned interval (not on a rounded float).
            let sign_at =
                |p: Point| eval(f, x, &Ball::exact(dyadic(p.x)), 384).and_then(|v| ball_sign(&v));
            if !opposite(
                sign_at(left).map_err(enclosure_error)?,
                sign_at(right).map_err(enclosure_error)?,
            ) {
                return Err(enclosure_error(
                    "final endpoints lost their proven sign change",
                ));
            }
            let residual = eval(f, x, &span, 384)
                .and_then(|v| Ok(v.abs()?.bounds()?.1))
                .map_err(enclosure_error)?;
            return Ok(Outcome::Root(Enclosure {
                interval: span,
                residual,
                iterations,
            }));
        }
        if iterations == max_steps {
            break;
        }
        let mid = left.x.midpoint(right.x);
        let next = match method {
            Method::Chandrupatla => previous.map_or(mid, |c| chandrupatla(a, b, c, tol)),
            Method::Itp => itp(left, right, initial_width, radius_limit),
        };
        radius_limit *= 0.5;
        // When the interpolant hits an exact zero or a sign is unresolved,
        // preserve the sign-changing contract by sampling beside it. First
        // try the tolerance-sized neighborhood of that point.
        let mut updated = false;
        let near = tol.min(width) * 0.49;
        for candidate in [
            next,
            mid,
            next - near,
            next + near,
            left.x.midpoint(mid),
            mid.midpoint(right.x),
        ] {
            if !(left.x < candidate && candidate < right.x) {
                continue;
            }
            let q = sample(f, x, candidate)?;
            if q.sign == a.sign {
                previous = Some(a);
                a = q;
                updated = true;
                break;
            }
            if q.sign == b.sign {
                previous = Some(b);
                b = a;
                a = q;
                updated = true;
                break;
            }
        }
        if !updated {
            // No binary64 point inside the bracket has a proven sign (the
            // bracket is down to adjacent binary64 numbers, as for a
            // tolerance below binary64 resolution): go on with exact
            // dyadic points at rising precision.
            return refine(
                f,
                x,
                (dyadic(left.x), left.sign),
                dyadic(right.x),
                &tol_exact,
                iterations,
                max_steps,
            );
        }
    }
    let (left, right) = if a.x < b.x { (a, b) } else { (b, a) };
    Ok(Outcome::Partial {
        message: WORK_LIMIT,
        interval: Ball::from_bounds(dyadic(left.x), dyadic(right.x)).map_err(enclosure_error)?,
    })
}

/// The proven sign of `f` at the exact point `p`, at rising precision
/// (enough to resolve `p` itself, then more); `Unknown` when even the most
/// precise evaluation leaves it open.
fn sign_at(f: &Expr, x: &Expr, p: &Dyadic) -> Result<Sign> {
    let bits = u32::try_from(p.coefficient().bits())
        .unwrap_or(MAX_PRECISION)
        .saturating_add(64)
        .max(BITS);
    let point = Ball::exact(p.clone());
    for bits in [bits, bits.saturating_mul(2), bits.saturating_mul(4)] {
        let value = eval(f, x, &point, bits.min(MAX_PRECISION)).map_err(enclosure_error)?;
        let sign = ball_sign(&value).map_err(enclosure_error)?;
        if matches!(sign, Sign::Positive | Sign::Negative) {
            return Ok(sign);
        }
    }
    Ok(Sign::Unknown)
}

fn halve(sum: Dyadic) -> Result<Dyadic> {
    Dyadic::new(sum.coefficient().clone(), sum.exponent() - 1).map_err(enclosure_error)
}

/// Bisection between exact dyadic endpoints whose signs are proven
/// opposite (`lo` has `lo_sign`), once binary64 trial points can no longer
/// split the bracket. Each step halves the bracket, so the points (and the
/// working precision that resolves them) grow by about one bit per step.
fn refine(
    f: &Expr,
    x: &Expr,
    (mut lo, lo_sign): (Dyadic, Sign),
    mut hi: Dyadic,
    tol: &Dyadic,
    mut iterations: usize,
    max_steps: usize,
) -> Result<Outcome> {
    loop {
        let span = Ball::from_bounds(lo.clone(), hi.clone()).map_err(enclosure_error)?;
        let width = hi.sub(&lo).map_err(enclosure_error)?;
        if width.compare(tol).map_err(enclosure_error)? != Ordering::Greater {
            let bits = u32::try_from(span.midpoint().coefficient().bits())
                .unwrap_or(MAX_PRECISION)
                .saturating_add(128)
                .clamp(384, MAX_PRECISION);
            let residual = eval(f, x, &span, bits)
                .and_then(|v| Ok(v.abs()?.bounds()?.1))
                .map_err(enclosure_error)?;
            return Ok(Outcome::Root(Enclosure {
                interval: span,
                residual,
                iterations,
            }));
        }
        if iterations >= max_steps {
            return Ok(Outcome::Partial {
                message: WORK_LIMIT,
                interval: span,
            });
        }
        iterations += 1;
        let mid = halve(lo.add(&hi).map_err(enclosure_error)?)?;
        let quarter = halve(lo.add(&mid).map_err(enclosure_error)?)?;
        let three_quarters = halve(mid.add(&hi).map_err(enclosure_error)?)?;
        let mut moved = false;
        for p in [mid, quarter, three_quarters] {
            match sign_at(f, x, &p)? {
                sign if sign == lo_sign => lo = p,
                Sign::Positive | Sign::Negative => hi = p,
                _ => continue,
            }
            moved = true;
            break;
        }
        if !moved {
            return Ok(Outcome::Partial {
                message: NO_SIGNED_POINT,
                interval: span,
            });
        }
    }
}
