//! Additional scalar `findroot` methods, sharing the same working precision,
//! step limits, and residual check as the secant method.

use bela_mp::mpc;
use bela_mp::mpf::{self as mp, Mpf, Rnd};

use super::findroot::{FindRootOpts, verify};
use super::mpnum::{MpN, max, pow2};
use crate::error::{Error, Result};

pub(super) type Eval<'a> = dyn Fn(&MpN) -> Result<MpN> + 'a;

fn value_error(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

const NO_ROOT: &str =
    "Could not find root using the given solver.\nTry another starting point or tweak arguments.";

pub(super) fn findroot(
    solver: &str,
    f: &Eval<'_>,
    df: &Eval<'_>,
    d2f: &Eval<'_>,
    x0: &[MpN],
    opts: &FindRootOpts,
    wp: i64,
) -> Result<MpN> {
    let Some(initial) = x0.first() else {
        return Err(value_error("expected at least one starting point"));
    };
    let mut fx = f(initial)?;
    if fx.is_zero() {
        return Ok(initial.clone());
    }
    let tol = opts.tol.clone().unwrap_or_else(|| pow2(11 - wp));
    let limit = |default| opts.maxsteps.unwrap_or(default).max(1);
    let close = |x: &MpN, error: &Mpf| {
        let abs = x.abs(wp);
        let bound = mp::mpf_mul(&tol, max(&Mpf::one(), &abs), wp, Rnd::Nearest);
        mp::mpf_lt(error, &bound)
    };
    let mut last = None;
    let one = MpN::from_int(1, wp);
    let two = MpN::from_int(2, wp);
    let half = MpN::R(pow2(-1));
    let quarter = MpN::R(pow2(-2));
    let mid = |a: &MpN, b: &MpN| a.add(b, wp).mul(&half, wp);
    match solver {
        "newton" | "mnewton" | "halley" | "anewton" => {
            if x0.len() != 1 {
                return Err(value_error(format!(
                    "expected 1 starting point, got {}",
                    x0.len()
                )));
            }
            let mut x = initial.clone();
            let mut old_error = Mpf::zero();
            let mut slow = 0;
            let mut accelerations = 0;
            for _ in 0..limit(20) {
                crate::interrupt::check()?;
                if fx.is_zero() {
                    return Ok(x);
                }
                let next = if solver == "anewton" {
                    match accelerated_newton(f, df, &x, accelerations, wp) {
                        Ok(y) => y,
                        Err(Error::ZeroDivision(_)) => break,
                        Err(e) => return Err(e),
                    }
                } else {
                    let dx = df(&x)?;
                    let step = match solver {
                        "mnewton" => {
                            fx.div(&dx.sub(&fx.mul(&d2f(&x)?, wp).div(&dx, wp)?, wp), wp)?
                        }
                        "halley" => two.mul(&fx, wp).mul(&dx, wp).div(
                            &two.mul(&dx.mul(&dx, wp), wp)
                                .sub(&fx.mul(&d2f(&x)?, wp), wp),
                            wp,
                        )?,
                        _ => fx.div(&dx, wp)?,
                    };
                    x.sub(&step, wp)
                };
                let error = next.sub(&x, wp).abs(wp);
                let done = close(&next, &error);
                last = Some(next.clone());
                if done {
                    break;
                }
                if solver == "anewton" && !error.is_zero() {
                    let change = MpN::R(error.clone()).sub(&MpN::R(old_error), wp).abs(wp);
                    if mp::mpf_lt(&change, &error) {
                        slow += 1;
                    }
                    if slow >= 3 && accelerations < 6 {
                        accelerations += 1;
                        slow = 0;
                    }
                    old_error = error;
                }
                x = next;
                fx = f(&x)?;
            }
        }
        "muller" => {
            if x0.len() > 3 {
                return Err(value_error(format!(
                    "expected 1, 2 or 3 starting points, got {}",
                    x0.len()
                )));
            }
            let mut a = initial.clone();
            let mut b = x0.get(1).cloned().unwrap_or_else(|| a.add(&quarter, wp));
            let mut z = x0.get(2).cloned().unwrap_or_else(|| b.add(&quarter, wp));
            let mut fa = fx;
            let mut fb = f(&b)?;
            let mut fz = f(&z)?;
            for _ in 0..limit(30) {
                crate::interrupt::check()?;
                if fz.is_zero() {
                    return Ok(z);
                }
                let bz = fb.sub(&fz, wp).div(&b.sub(&z, wp), wp)?;
                let az = fa.sub(&fz, wp).div(&a.sub(&z, wp), wp)?;
                let ab = fa.sub(&fb, wp).div(&a.sub(&b, wp), wp)?;
                let w = bz.add(&az, wp).sub(&ab, wp);
                let d = ab.sub(&bz, wp).div(&a.sub(&z, wp), wp)?;
                if w.is_zero() && d.is_zero() {
                    break;
                }
                let four = MpN::from_int(4, wp);
                let r = sqrt(&w.mul(&w, wp).sub(&four.mul(&fz, wp).mul(&d, wp), wp), wp)?;
                let plus = w.add(&r, wp);
                let minus = w.sub(&r, wp);
                let denom = if mp::mpf_gt(&minus.abs(wp), &plus.abs(wp)) {
                    &minus
                } else {
                    &plus
                };
                let next = z.sub(&two.mul(&fz, wp).div(denom, wp)?, wp);
                let error = next.sub(&z, wp).abs(wp);
                last = Some(next.clone());
                if close(&next, &error) {
                    break;
                }
                (a, b, z) = (b, z, next);
                (fa, fb, fz) = (fb, fz, f(&z)?);
            }
        }
        "bisect" | "illinois" | "anderson" | "pegasus" | "ridder" => {
            let [mut a, mut b] = x0.to_vec().try_into().map_err(|_: Vec<_>| {
                value_error(format!("expected interval of 2 points, got {}", x0.len()))
            })?;
            let mut fa = fx;
            let mut fb = f(&b)?;
            if fb.is_zero() {
                return Ok(b);
            }
            // Halving the interval gains one bit per step: as many steps as
            // the precision has bits, and some more for a wide interval.
            let halving = matches!(solver, "bisect" | "ridder");
            let bits = usize::try_from(wp).unwrap_or(0) + 64;
            let mut previous: Option<MpN> = None;
            for _ in 0..limit(if halving { bits.max(100) } else { 30 }) {
                crate::interrupt::check()?;
                let width = b.sub(&a, wp);
                if width.is_zero() {
                    break;
                }
                let mut error = width.abs(wp);
                let (z, fz) = if solver == "bisect" {
                    let m = mid(&a, &b);
                    let fm = f(&m)?;
                    (m, fm)
                } else if solver == "ridder" {
                    let m = mid(&a, &b);
                    let fm = f(&m)?;
                    if fm.is_zero() {
                        return Ok(m);
                    }
                    let s = MpN::from_int(i64::from(sign(&fa.sub(&fb, wp))?), wp);
                    let r = sqrt(&fm.mul(&fm, wp).sub(&fa.mul(&fb, wp), wp), wp)?;
                    let z = m.add(&m.sub(&a, wp).mul(&s, wp).mul(&fm, wp).div(&r, wp)?, wp);
                    let fz = f(&z)?;
                    // The points z converge quickly, while only one end of
                    // the interval may move.
                    if previous.is_some_and(|p| close(&z, &z.sub(&p, wp).abs(wp))) {
                        last = Some(z);
                        break;
                    }
                    previous = Some(z.clone());
                    // The midpoint keeps the interval shrinking.
                    if sign(&fm)? == sign(&fa)? {
                        (a, fa) = (m, fm);
                    } else {
                        (b, fb) = (m, fm);
                    }
                    (z, fz)
                } else {
                    let slope = fb.sub(&fa, wp).div(&width, wp)?;
                    let z = a.sub(&fa.div(&slope, wp)?, wp);
                    let fz = f(&z)?;
                    (z, fz)
                };
                if fz.is_zero() {
                    return Ok(z);
                }
                if solver != "bisect" && mp::mpf_lt(&fz.abs(wp), &tol) {
                    last = Some(z);
                    break;
                }
                let opposite = sign(&fz)? != sign(&fb)?;
                if solver == "bisect" || solver == "ridder" {
                    if opposite {
                        a = z;
                        fa = fz;
                    } else {
                        b = z;
                        fb = fz;
                    }
                    error = b.sub(&a, wp).abs(wp);
                } else if opposite {
                    (a, b, fa, fb) = (b, z, fb, fz);
                } else {
                    let scale = match solver {
                        "pegasus" => fb.div(&fb.add(&fz, wp), wp)?,
                        "anderson" => {
                            let s = one.sub(&fz.div(&fb, wp)?, wp);
                            if sign(&s)? > 0 { s } else { half.clone() }
                        }
                        _ => half.clone(),
                    };
                    fa = scale.mul(&fa, wp);
                    b = z;
                    fb = fz;
                }
                let next = mid(&a, &b);
                let done = close(&next, &error);
                last = Some(next);
                if done {
                    break;
                }
            }
        }
        // `findroot` supplies `norm` to MDNewton only for a system.
        "mdnewton" => return Err(Error::Key("'norm'".into())),
        _ => return Err(value_error("could not recognize solver")),
    }
    let x = last.ok_or_else(|| value_error(NO_ROOT))?;
    if opts.verify {
        verify(&f(&x)?.abs(wp), &tol, wp)?;
    }
    Ok(x)
}

fn sign(x: &MpN) -> Result<i32> {
    match x {
        MpN::R(r) if !r.is_special() => Ok(mp::mpf_sign(r)),
        MpN::R(_) => Err(value_error("non-finite function value in interval solver")),
        MpN::C(_) => Err(Error::Type(
            "no ordering relation is defined for complex numbers".into(),
        )),
    }
}

fn sqrt(x: &MpN, wp: i64) -> Result<MpN> {
    let r = match x {
        MpN::R(r) if mp::mpf_sign(r) >= 0 => mp::mpf_sqrt(r, wp, Rnd::Nearest).map(MpN::R),
        MpN::R(r) => mpc::mpc_sqrt(&(r.clone(), Mpf::zero()), wp, Rnd::Nearest).map(MpN::C),
        MpN::C(z) => mpc::mpc_sqrt(z, wp, Rnd::Nearest).map(MpN::C),
    };
    r.map_err(|_| value_error("could not compute square root in findroot"))
}

/// Apply Newton's fixed-point map with the requested number of nested
/// Steffensen accelerations (`anewton`). The driver caps nesting to bound
/// the work per step even if the caller requests arbitrarily many steps.
fn accelerated_newton(f: &Eval<'_>, df: &Eval<'_>, x: &MpN, levels: usize, wp: i64) -> Result<MpN> {
    if levels == 0 {
        let fx = f(x)?;
        return if fx.is_zero() {
            Ok(x.clone())
        } else {
            Ok(x.sub(&fx.div(&df(x)?, wp)?, wp))
        };
    }
    let y = accelerated_newton(f, df, x, levels - 1, wp)?;
    if y == *x {
        return Ok(y);
    }
    let z = accelerated_newton(f, df, &y, levels - 1, wp)?;
    let d = y.sub(x, wp);
    Ok(x.sub(&d.mul(&d, wp).div(&z.sub(&y, wp).sub(&d, wp), wp)?, wp))
}
