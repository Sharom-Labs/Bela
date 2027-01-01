//! Values by `evalf` with every special function found by itself: many of them
//! together take too much work, and each may be needed in several values.
use super::{
    ADDED, DIGITS, ENCLOSED, Evaluated, Unknown, VALUE, accurate, enclosed, enclosed_or_evalf,
    error_of, is_elementary,
};
use crate::expr::{Context, Expr};
use crate::hash::ExprMap;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_ball_eval::{Ball, ComplexBall, Dyadic};
use num_complex::Complex64;

/// The digits of a special function: twice those of a double, so that terms
/// may cancel.
const FUNCTION_DIGITS: usize = 30;
/// The relative error that such a value may have.
const FUNCTION_ERROR: f64 = 1e-28;
/// One part of this many is the step to find how much a value depends on one
/// of its functions.
const STEPS: i64 = 100_000;

/// The parts of the special functions that were found, exact numbers.
pub(super) type Functions = ExprMap<Option<(Expr, Expr)>>;

/// The value of `around` with each placeholder replaced by the value of its
/// special function. `None` also where the error of the functions, as far as it
/// reaches the value, is more than the check accepts.
pub(super) fn value(
    c: &Context,
    around: &Expr,
    functions: &[(Expr, Expr)],
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<Complex64> {
    let mut parts = vec![];
    for (h, _) in functions {
        parts.push(function(c, h, at, evaluated)?);
    }
    // With their errors as the radii, one enclosure tells how far those reach.
    let accepted = ADDED * evaluated.accepted;
    if is_elementary(around) {
        let known: Option<Vec<_>> = functions
            .iter()
            .zip(&parts)
            .map(|((_, placeholder), part)| Some((placeholder.clone(), ball(part)?)))
            .collect();
        let found = known.and_then(|known| enclosed(around, at, &known, accepted));
        if found.is_some() {
            return found;
        }
    }
    let mut put = |moved: Option<usize>| {
        let mut at = at.clone();
        for (k, ((_, placeholder), (re, im))) in functions.iter().zip(&parts).enumerate() {
            let step = i64::from(moved == Some(k));
            let scale = c.rat((STEPS + step).into(), STEPS.into());
            let z = c.add_(vec![
                c.mul_(vec![scale.clone(), re.clone()]),
                c.mul_(vec![scale, im.clone(), c.imaginary_unit()]),
            ]);
            at.insert(placeholder.clone(), z);
        }
        enclosed_or_evalf(evaluated, around, &at, |evaluated, limit| {
            limited_to(evaluated, limit, || {
                let e = crate::subs::xreplace(std::slice::from_ref(around), &at);
                e.ok()
                    .and_then(|mut e| e.pop())
                    .map_or(Ok(None), |e| accurate(c, &e, 15))
            })
        })
    };
    let found = put(None)?;
    let mut error = 0.0;
    for k in 0..functions.len() {
        error += (put(Some(k))? - found).norm() * STEPS as f64 * FUNCTION_ERROR;
    }
    (error + DIGITS * found.norm() <= accepted * found.norm()).then_some(found)
}

/// An enclosure of a special function with the parts that [`function`] finds.
fn ball((re, im): &(Expr, Expr)) -> Option<ComplexBall> {
    let size = re.as_number()?.to_f64().hypot(im.as_number()?.to_f64());
    let error = Dyadic::from_f64(size * FUNCTION_ERROR * 1.01)?;
    let part = |x: &Expr| {
        let x = bela_ball_eval::evaluate_complex_at(x, &[], ENCLOSED)
            .ok()?
            .re;
        if x.midpoint().is_zero() {
            // A real or an imaginary number, not one with a small part.
            return Some(x);
        }
        Ball::new(x.midpoint().clone(), x.radius().add(&error).ok()?).ok()
    };
    Some(ComplexBall {
        re: part(re)?,
        im: part(im)?,
    })
}

/// The real and the imaginary part of the special function `h`.
fn function(
    c: &Context,
    h: &Expr,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<(Expr, Expr)> {
    let h = limited(evaluated, || {
        crate::subs::xreplace(std::slice::from_ref(h), at)
            .ok()?
            .pop()
    })?;
    if let Some(known) = evaluated.functions.get(&h) {
        evaluated.expensive |= known.is_none();
        return known.clone();
    }
    let before = std::mem::take(&mut evaluated.expensive);
    let parts = limited(evaluated, || {
        let options = crate::build::evalf::EvalfOptions::default();
        let v = c.evalf(&h, FUNCTION_DIGITS as _, &options).ok()?;
        let (re, im) = c.as_real_imag(&v, true, None)?;
        let (x, y) = (re.as_number()?, im.as_number()?);
        let (re, im) = (x.to_f64(), y.to_f64());
        let size = re.hypot(im);
        let error = error_of(x, re).max(error_of(y, im));
        // A number too small or too large for a double has no size here.
        if !size.is_finite() || size < f64::MIN_POSITIVE || error > FUNCTION_ERROR * size {
            return None;
        }
        let exact = |n: &Number| match n {
            Number::Float(n) => n
                .to_big_rational()
                .map(|r| c.number(Number::from_big_rational(r))),
            n => Some(c.number(n.clone())),
        };
        Some((exact(x)?, exact(y)?))
    });
    // Only a value that took too much work is known to be out of reach.
    if parts.is_some() || evaluated.expensive {
        evaluated.functions.insert(h, parts.clone());
    }
    evaluated.expensive |= before;
    parts
}

/// What `f` finds within the work left for one value.
fn limited<T>(evaluated: &mut Evaluated, f: impl FnOnce() -> Option<T>) -> Option<T> {
    let found = limited_to(evaluated, VALUE, || Ok(f()));
    evaluated.expensive |= matches!(found, Err(Unknown::Expensive));
    found.ok().flatten()
}

/// What `f` finds within `limit` and the work left.
fn limited_to<T>(
    evaluated: &mut Evaluated,
    limit: u64,
    f: impl FnOnce() -> Result<Option<T>, Unknown>,
) -> Result<Option<T>, Unknown> {
    let limit = limit.min(evaluated.work);
    if limit == 0 {
        return Err(Unknown::Expensive);
    }
    let found = bela_par::work::limited(limit, || {
        let (found, capped) = crate::build::evalf::with_precision_ceiling(evaluated.precision, f);
        evaluated.imprecise |= capped;
        (found, capped)
    });
    let failed = crate::build::take_pending_error().is_some();
    evaluated.work -= found.as_ref().map_or(limit, |(_, used)| *used);
    let Some(((found, capped), _)) = found else {
        return Err(Unknown::Expensive);
    };
    if capped {
        return Err(Unknown::Imprecise);
    }
    if failed { Ok(None) } else { found }
}
