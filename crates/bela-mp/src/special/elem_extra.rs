//! More mpmath context functions on Python-level numbers, for the Bessel,
//! Airy and elliptic functions: `cbrt`, `root`, `acos`, `acosh`, `nint`,
//! `cos_sin`, `cospi_sinpi`, `conj` and `isnormal` (`ctx_mp.py`,
//! `libmpc.py`).

use num_traits::Zero;

use super::ctx::{R, RND, prec};
use super::elem::wrap;
use super::value::V;
use crate::elefun::*;
use crate::mpc::*;
use crate::mpf::*;

/// `ctx.cbrt(x)`.
pub(crate) fn cbrt(x: &V) -> R<V> {
    wrap(x, mpf_cbrt, mpc_cbrt)
}

/// `ctx.acos(x)`.
pub(crate) fn acos(x: &V) -> R<V> {
    wrap(x, mpf_acos, mpc_acos)
}

/// `ctx.acosh(x)`.
pub(crate) fn acosh(x: &V) -> R<V> {
    wrap(x, mpf_acosh, mpc_acosh)
}

/// `ctx.nint(x)`.
pub(crate) fn nint(x: &V) -> R<V> {
    wrap(
        x,
        |x, p, r| Ok(mpf_nint(x, p, r)),
        |z, p, r| Ok(mpc_nint(z, p, r)),
    )
}

/// `ctx.conj(x)`.
pub(crate) fn conj(x: &V) -> R<V> {
    wrap(
        x,
        |x, p, r| Ok(mpf_pos(x, p, r)),
        |z, p, r| Ok(mpc_conjugate(z, p, r)),
    )
}

/// `ctx.isnormal(x)`: nonzero and finite (for a complex number, its
/// nonzero parts).
pub(crate) fn isnormal(x: &V) -> bool {
    let n = |x: &Mpf| !x.man.is_zero();
    match x.cv() {
        V::R(x) => n(&x),
        V::C((re, im)) => {
            if re.is_zero() {
                n(&im)
            } else if im.is_zero() {
                n(&re)
            } else {
                n(&re) && n(&im)
            }
        }
        _ => unreachable!(),
    }
}

/// `ctx.root(x, n)` (`ctx._nthroot`).
pub(crate) fn root(x: &V, n: i64) -> R<V> {
    let p = prec();
    match x.cv() {
        V::R(a) => match mpf_nthroot(&a, n, p, RND) {
            Ok(v) => Ok(V::R(v)),
            Err(MpError::ComplexResult) => Ok(V::C(mpc_nthroot(&(a, Mpf::zero()), n, p, RND)?)),
            Err(e) => Err(e.into()),
        },
        V::C(z) => Ok(V::C(mpc_nthroot(&z, n, p, RND)?)),
        _ => unreachable!(),
    }
}

/// The complex products of `mpc_cos_sin` and `mpc_cos_sin_pi` from the
/// real parts `(c, s)` and hyperbolic parts `(ch, sh)` at `wp`.
fn combine(c: &Mpf, s: &Mpf, ch: &Mpf, sh: &Mpf, p: i64) -> (V, V) {
    let cim = mpf_mul(s, sh, p, RND);
    (
        V::C((mpf_mul(c, ch, p, RND), mpf_neg(&cim, 0, ROUND_FAST))),
        V::C((mpf_mul(s, ch, p, RND), mpf_mul(c, sh, p, RND))),
    )
}

/// `ctx.cos_sin(x)`.
pub(crate) fn cos_sin(x: &V) -> R<(V, V)> {
    let p = prec();
    let cs = |a: &Mpf, p, r| mpf_cos_sin(a, p, r, CosSin::Both, false).map(CosSinOut::pair);
    Ok(match x.cv() {
        V::R(a) => {
            let (c, s) = cs(&a, p, RND)?;
            (V::R(c), V::R(s))
        }
        V::C((a, b)) => {
            if a.is_zero() {
                let (ch, sh) = mpf_cosh_sinh(&b, p, RND);
                return Ok((V::C((ch, Mpf::zero())), V::C((Mpf::zero(), sh))));
            }
            if b.is_zero() {
                let (c, s) = cs(&a, p, RND)?;
                return Ok((V::C((c, Mpf::zero())), V::C((s, Mpf::zero()))));
            }
            let wp = p + 6;
            let (c, s) = cs(&a, wp, ROUND_FAST)?;
            let (ch, sh) = mpf_cosh_sinh(&b, wp, ROUND_FAST);
            combine(&c, &s, &ch, &sh, p)
        }
        _ => unreachable!(),
    })
}

/// `ctx.cospi_sinpi(x)`.
pub(crate) fn cospi_sinpi(x: &V) -> R<(V, V)> {
    let p = prec();
    Ok(match x.cv() {
        V::R(a) => {
            let (c, s) = mpf_cos_sin_pi(&a, p, RND);
            (V::R(c), V::R(s))
        }
        V::C((a, b)) => {
            if b.is_zero() {
                let (c, s) = mpf_cos_sin_pi(&a, p, RND);
                return Ok((V::C((c, Mpf::zero())), V::C((s, Mpf::zero()))));
            }
            let b = mpf_mul(&b, &mpf_pi(p + 5, ROUND_FAST), p + 5, ROUND_FAST);
            if a.is_zero() {
                let (ch, sh) = mpf_cosh_sinh(&b, p, RND);
                return Ok((V::C((ch, Mpf::zero())), V::C((Mpf::zero(), sh))));
            }
            let wp = p + 6;
            let (c, s) = mpf_cos_sin_pi(&a, wp, ROUND_FAST);
            let (ch, sh) = mpf_cosh_sinh(&b, wp, ROUND_FAST);
            combine(&c, &s, &ch, &sh, p)
        }
        _ => unreachable!(),
    })
}
