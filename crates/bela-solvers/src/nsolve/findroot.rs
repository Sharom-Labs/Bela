//! mpmath's `findroot`: the `Secant` solver for one dimension and
//! `MDNewton` for systems, driven as `findroot` drives them (precision
//! plus 20 bits, `tol = eps*2**10`, `maxsteps`, `verify`).
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::mpf::{self as mp, Mpf, Rnd};

use super::lu::lu_solve;
use super::mpnum::{MpN, max, pow2};
use crate::error::{Error, Result};

/// A function of the variables: one value per equation.
pub type Fun<'a> = dyn Fn(&[MpN]) -> Result<Vec<MpN>> + 'a;
/// The Jacobian: its rows.
pub type Jac<'a> = dyn Fn(&[MpN]) -> Result<Vec<Vec<MpN>>> + 'a;

/// The options of `findroot` that `nsolve` passes on.
pub struct FindRootOpts {
    /// `tol`, at the working precision; `None` for `eps*2**10`.
    pub tol: Option<Mpf>,
    pub maxsteps: Option<usize>,
    pub verify: bool,
}

fn value_error(m: &str) -> Error {
    Error::InvalidArgument(m.into())
}

/// `norm(x, inf)` of a vector, or `abs` of a number.
fn norm(xs: &[MpN], prec: i64) -> Mpf {
    let mut it = xs.iter().map(|x| x.abs(prec));
    let first = it.next().unwrap_or_else(Mpf::zero);
    it.fold(first, |m, v| max(&m, &v).clone())
}

/// One-dimensional `findroot(f, x0)` with `Secant`.
pub fn findroot_secant(
    f: &dyn Fn(&MpN) -> Result<MpN>,
    x0: &[MpN],
    opts: &FindRootOpts,
    wp: i64,
) -> Result<MpN> {
    let tol = opts.tol.clone().unwrap_or_else(|| pow2(11 - wp));
    let first = x0
        .first()
        .ok_or_else(|| value_error("expected at least one starting point"))?;
    let fx = f(first)?;
    if fx.abs(wp).is_zero() {
        return Ok(first.clone());
    }
    let (mut a, mut b) = match x0.len() {
        1 => {
            let quarter = MpN::R(mp::from_float(0.25, wp, Rnd::Nearest));
            (x0[0].clone(), x0[0].add(&quarter, wp))
        }
        2 => (x0[0].clone(), x0[1].clone()),
        n => {
            return Err(value_error(&format!(
                "expected 1 or 2 starting points, got {n}"
            )));
        }
    };
    let maxsteps = opts.maxsteps.unwrap_or(30);
    let mut fa = f(&a)?;
    let mut i = 0;
    let mut last: Option<MpN> = None;
    loop {
        // `Secant.__iter__`
        let fb = f(&b)?;
        let l = b.sub(&a, wp);
        if l.is_zero() {
            break;
        }
        let s = fb.sub(&fa, wp).div(&l, wp)?;
        if s.is_zero() {
            break;
        }
        let next = b.sub(&fb.div(&s, wp)?, wp);
        a = b;
        b = next;
        fa = fb;
        let error = l.abs(wp);
        // `findroot`'s loop
        i += 1;
        last = Some(b.clone());
        let scale = max(&Mpf::one(), &b.abs(wp)).clone();
        let bound = mp::mpf_mul(&tol, &scale, wp, Rnd::Nearest);
        if mp::mpf_lt(&error, &bound) || i >= maxsteps {
            break;
        }
    }
    let Some(x) = last else {
        return Err(value_error(
            "Could not find root using the given solver.\nTry another starting point or tweak arguments.",
        ));
    };
    if opts.verify {
        let r = f(&x)?.abs(wp);
        verify(&r, &tol, wp)?;
    }
    Ok(x)
}

/// `verify`: `norm(f(x))**2 > tol` fails.
pub(super) fn verify(r: &Mpf, tol: &Mpf, wp: i64) -> Result<()> {
    let sq = mp::mpf_mul(r, r, wp, Rnd::Nearest);
    if sq.is_special() || mp::mpf_gt(&sq, tol) {
        let dps = mp::prec_to_dps(wp);
        return Err(value_error(&format!(
            "Could not find root within given tolerance. ({} > {})\nTry another starting point or tweak arguments.",
            mp::to_str(&sq, dps, true, None, None, false),
            mp::to_str(tol, dps, true, None, None, false)
        )));
    }
    Ok(())
}

/// Multidimensional `findroot(f, x0, J=J)` with `MDNewton`.
pub fn findroot_mdnewton(
    f: &Fun<'_>,
    jac: &Jac<'_>,
    x0: &[MpN],
    opts: &FindRootOpts,
    wp: i64,
) -> Result<Vec<MpN>> {
    let tol = opts.tol.clone().unwrap_or_else(|| pow2(11 - wp));
    let mut fx = f(x0)?;
    let mut fxnorm = norm(&fx, wp);
    if fxnorm.is_zero() {
        return Ok(x0.to_vec());
    }
    let maxsteps = opts.maxsteps.unwrap_or(10);
    let mut x = x0.to_vec();
    let mut i = 0;
    let mut cancel = false;
    let mut yielded = false;
    while !cancel {
        // `MDNewton.__iter__`
        let fxn: Vec<MpN> = fx.iter().map(|v| v.neg(wp)).collect();
        let jx = jac(&x)?;
        let s = lu_solve(&jx, &fxn, wp)?;
        let mut l = MpN::from_int(1, wp);
        let half = MpN::from_int(2, wp);
        let mut x1: Vec<MpN> = x.iter().zip(&s).map(|(a, b)| a.add(b, wp)).collect();
        loop {
            if x1 == x {
                cancel = true;
                break;
            }
            fx = f(&x1)?;
            let newnorm = norm(&fx, wp);
            if mp::mpf_lt(&newnorm, &fxnorm) {
                fxnorm = newnorm;
                x = x1;
                break;
            }
            l = l.div(&half, wp)?;
            x1 = x
                .iter()
                .zip(&s)
                .map(|(a, b)| a.add(&l.mul(b, wp), wp))
                .collect();
        }
        // yield (x0, fxnorm) to `findroot`'s loop
        yielded = true;
        i += 1;
        let scale = max(&Mpf::one(), &norm(&x, wp)).clone();
        let bound = mp::mpf_mul(&tol, &scale, wp, Rnd::Nearest);
        if mp::mpf_lt(&fxnorm, &bound) || i >= maxsteps {
            break;
        }
    }
    if !yielded {
        return Err(value_error(
            "Could not find root using the given solver.\nTry another starting point or tweak arguments.",
        ));
    }
    if opts.verify {
        let r = norm(&f(&x)?, wp);
        verify(&r, &tol, wp)?;
    }
    Ok(x)
}
