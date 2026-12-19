//! Interval Newton with subdivision, for intervals whose endpoints do not
//! prove a sign change. A root is returned only with a certificate: the
//! Newton operator maps a box strictly into itself (existence and
//! uniqueness), or a subdivision point proves a sign change, which the
//! bracketing search then narrows. Boxes are discarded only when ball
//! arithmetic excludes zero. Anything else is an error, never a guess.
use std::cmp::Ordering;

use bela_ball::{Ball, Dyadic, Precision};
use bela_ball_eval::{Sign, ball_sign};
use bela_core::{Context, Error, Expr, Result};

use super::bracket::{self, Enclosure, Method, Outcome, eval};

const BITS: u32 = 192;
const MAX_BOXES: usize = 2048;

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::NoConvergence(format!("cannot certify a root on the interval: {error}"))
}

fn dyadic(x: f64) -> Dyadic {
    Dyadic::from_f64(x).expect("finite subdivision point")
}

fn less(a: &Dyadic, b: &Dyadic) -> Result<bool> {
    Ok(a.compare(b).map_err(failed)? == Ordering::Less)
}

fn inward(endpoint: &Dyadic, lower: bool) -> Result<f64> {
    let mut value = endpoint.round_f64();
    if value.is_finite() {
        let relation = dyadic(value).compare(endpoint).map_err(failed)?;
        if lower && relation == Ordering::Less {
            value = value.next_up();
        } else if !lower && relation == Ordering::Greater {
            value = value.next_down();
        }
    }
    if !value.is_finite() {
        return Err(invalid("interval endpoints must fit finite binary64"));
    }
    Ok(value)
}

fn sign_at(f: &Expr, x: &Expr, at: f64) -> Sign {
    let point = Ball::exact(dyadic(at));
    for bits in [64, BITS, 384] {
        match eval(f, x, &point, bits).map(|v| ball_sign(&v)) {
            Ok(Ok(sign)) if sign != Sign::Unknown => return sign,
            Ok(Ok(_)) => (),
            _ => return Sign::Unknown,
        }
    }
    Sign::Unknown
}

fn opposite(a: Sign, b: Sign) -> bool {
    matches!(
        (a, b),
        (Sign::Positive, Sign::Negative) | (Sign::Negative, Sign::Positive)
    )
}

// N(I) = m - f(m) / f'(I), or None when f'(I) contains zero or either
// evaluation fails.
fn newton_image(
    f: &Expr,
    df: &Expr,
    x: &Expr,
    lo: &Dyadic,
    hi: &Dyadic,
    bits: u32,
) -> Option<Ball> {
    let p = Precision::new(bits).ok()?;
    let span = Ball::from_bounds(lo.clone(), hi.clone()).ok()?;
    let slope = eval(df, x, &span, bits).ok()?;
    if ball_sign(&slope).ok()? == Sign::Unknown {
        return None;
    }
    let m = Ball::exact(span.midpoint().clone());
    let value = eval(f, x, &m, bits).ok()?;
    m.sub(&value.div(&slope, p).ok()?, p).ok()
}

// Shrink a box known to hold exactly one root until its width is at most tol.
fn contract(
    f: &Expr,
    df: &Expr,
    x: &Expr,
    mut lo: Dyadic,
    mut hi: Dyadic,
    tol: f64,
    max_steps: usize,
) -> Result<Enclosure> {
    let tol = dyadic(tol);
    let mut bits = BITS;
    for iterations in 0..=max_steps {
        let width = hi.sub(&lo).map_err(failed)?;
        if width.compare(&tol).map_err(failed)? != Ordering::Greater {
            let interval = Ball::from_bounds(lo, hi).map_err(failed)?;
            let residual = eval(f, x, &interval, 384)
                .and_then(|v| Ok(v.abs()?.bounds()?.1))
                .map_err(failed)?;
            return Ok(Enclosure {
                interval,
                residual,
                iterations,
            });
        }
        let Some(image) = newton_image(f, df, x, &lo, &hi, bits) else {
            return Err(failed("the derivative enclosure lost its sign"));
        };
        let (a, b) = image.bounds().map_err(failed)?;
        let next_lo = if less(&lo, &a)? { a } else { lo.clone() };
        let next_hi = if less(&b, &hi)? { b } else { hi.clone() };
        if !less(&next_lo, &lo)?
            && !less(&lo, &next_lo)?
            && !less(&next_hi, &hi)?
            && !less(&hi, &next_hi)?
        {
            if bits >= 1536 {
                return Err(failed("insufficient precision to narrow the enclosure"));
            }
            bits *= 2;
        }
        (lo, hi) = (next_lo, next_hi);
    }
    Err(failed("work budget reached (budget=)"))
}

pub(super) fn solve(
    ctx: &Context,
    f: &Expr,
    x: &Expr,
    lo: Dyadic,
    hi: Dyadic,
    tol: f64,
    max_steps: usize,
) -> Result<Enclosure> {
    let (lo, hi) = (inward(&lo, true)?, inward(&hi, false)?);
    if !(lo < hi) {
        return Err(invalid("over= needs distinct increasing finite endpoints"));
    }
    // The derivative is optional: without it, subdivision can still exclude
    // boxes and find sign changes. With it, its own poles must be ruled out
    // on a box before the enclosure is trusted, which the evaluator does by
    // failing on a division by a ball that contains zero.
    let df = bela_core::diff::diff(f, x)
        .ok()
        .filter(|df| bracket::possible_poles(ctx, df, x).is_ok());
    let mut boxes = vec![(lo, hi, sign_at(f, x, lo), sign_at(f, x, hi))];
    let mut visited = 0;
    // Depth-first, left box last on the stack, so the leftmost root wins.
    while let Some((a, b, sa, sb)) = boxes.pop() {
        visited += 1;
        if visited > MAX_BOXES {
            return Err(failed(
                "no sign change, and interval Newton did not isolate a simple root within the work limit",
            ));
        }
        if opposite(sa, sb) {
            let (left, right) = (Ball::exact(dyadic(a)), Ball::exact(dyadic(b)));
            let ends = [&left, &right];
            if let Outcome::Root(r) =
                bracket::solve(ctx, f, x, ends, tol, max_steps, Method::Chandrupatla)?
            {
                return Ok(r);
            }
        }
        let span = Ball::from_bounds(dyadic(a), dyadic(b)).map_err(failed)?;
        let excluded = eval(f, x, &span, BITS)
            .ok()
            .and_then(|v| ball_sign(&v).ok())
            .is_some_and(|s| s != Sign::Unknown);
        if excluded {
            continue;
        }
        let (mut a, mut b) = (a, b);
        if let Some(df) = &df
            && let Some(image) = newton_image(f, df, x, &dyadic(a), &dyadic(b), BITS)
        {
            let (na, nb) = image.bounds().map_err(failed)?;
            if less(&dyadic(a), &na)? && less(&nb, &dyadic(b))? {
                return contract(f, df, x, na, nb, tol, max_steps);
            }
            if less(&nb, &dyadic(a))? || less(&dyadic(b), &na)? {
                continue;
            }
            // Keep only N(I) ∩ I, rounded outward to binary64 inside I.
            let down = inward(&na, false)?.max(a);
            let up = inward(&nb, true)?.min(b);
            if down < up {
                (a, b) = (down, up);
            }
        }
        let mid = a.midpoint(b);
        if !(a < mid && mid < b) {
            return Err(failed("the interval cannot be subdivided in binary64"));
        }
        let sm = sign_at(f, x, mid);
        let (sa, sb) = (sign_at(f, x, a), sign_at(f, x, b));
        boxes.push((mid, b, sm, sb));
        boxes.push((a, mid, sa, sm));
    }
    Err(Error::NoConvergence(
        "no root in the interval: ball arithmetic excludes zero throughout".into(),
    ))
}
