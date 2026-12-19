//! Error functions: `mpf_erf` and `mpf_erfc` of mpmath's
//! `libmp/libhyper.py`, and `erf`, `erfc`, `erfi`, `erfinv` of
//! `mpmath/functions/expintegrals.py` (complex arguments go through
//! `1F1` and `U`).

use num_traits::{One, ToPrimitive, Zero};

use super::ctx::{Kw, PrecGuard, R, add_prec, value_err};
use super::elem::{fneg_exact, sign, sqrt, square_exp_arg};
use super::hyper::{hyper, hyperu};
use super::value::V;
use super::wrapped;
use crate::elefun::{mpf_exp, mpf_pi, pi_fixed};
use crate::int::{Int, sqrt_fixed};
use crate::mpf::*;

/// `mpf_erf(x, prec, rnd)`.
pub fn mpf_erf(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    if man.is_zero() {
        if x.is_zero() {
            return Mpf::zero();
        }
        if x.is_inf() {
            return Mpf::one();
        }
        if x.is_ninf() {
            return Mpf::none();
        }
        return Mpf::nan();
    }
    let size = exp + bc;
    let lg = (prec as f64).ln() / 2f64.ln();
    if size > 3 && (2 * (&size - 1)).to_f64() + 0.528766 > lg {
        return if sign == 1 {
            mpf_perturb(&Mpf::none(), 0, prec, rnd)
        } else {
            mpf_perturb(&Mpf::one(), 1, prec, rnd)
        };
    }
    if size < -prec {
        let x = mpf_shift(x, 1);
        let c = mpf_sqrt(&mpf_pi(prec + 20, ROUND_FAST), prec + 20, ROUND_FAST).unwrap();
        return mpf_div(&x, &c, prec, rnd).unwrap();
    }
    let wp = prec
        + size
            .abs()
            .to_i64()
            .expect("erf magnitude bounded by requested precision")
        + 25;
    let mut t = to_fixed(x, wp);
    if t < Int::zero() {
        t = -t;
    }
    let t2 = (&t * &t) >> wp as usize;
    let mut s = t.clone();
    let mut k: i64 = 1;
    loop {
        t = ((&t * &t2) >> wp as usize) / k;
        let term = &t / (2 * k + 1);
        if k & 1 == 1 {
            s -= &term;
        } else {
            s += &term;
        }
        k += 1;
        if term.is_zero() {
            break;
        }
    }
    let mut s = (s << (wp + 1) as usize) / sqrt_fixed(&pi_fixed(wp), wp);
    if sign == 1 {
        s = -s;
    }
    from_man_exp(s, -wp, prec, rnd)
}

/// `erfc_check_series(x, prec)`.
fn erfc_check_series(x: &Mpf, prec: i64) -> MpResult<bool> {
    let n = to_int(x, None)?;
    // Python squares the integer before converting it for multiplication
    // by 1.44. An overflowing conversion raises; it does not yield inf.
    let square = &n * &n;
    let square = square
        .to_f64()
        .filter(|v| v.is_finite())
        .ok_or(MpError::OverflowMessage(
            "int too large to convert to float",
        ))?;
    Ok(square * 1.44 > prec as f64)
}

/// `mpf_erfc(x, prec, rnd)`.
pub fn mpf_erfc(x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    if man.is_zero() {
        if x.is_zero() {
            return Mpf::one();
        }
        if x.is_inf() {
            return Mpf::zero();
        }
        if x.is_ninf() {
            return Mpf::two();
        }
        return Mpf::nan();
    }
    let mut wp = prec + 20;
    let mag = bc + exp;
    wp += match crate::mpf::precision(&(2 * &mag).max(crate::exponent::Exponent::ZERO)) {
        Ok(p) => p,
        Err(e) => return crate::mpf::finish(Err(e)),
    };
    let regular_erf = sign == 1 || mag < 2;
    let use_series = if regular_erf {
        false
    } else {
        match erfc_check_series(x, wp) {
            Ok(value) => value,
            Err(error) => return crate::mpf::finish(Err(error)),
        }
    };
    if !use_series {
        if regular_erf {
            let e = mpf_erf(x, prec + 10, negative_rnd(rnd));
            return mpf_sub(&Mpf::one(), &e, prec, rnd);
        }
        let n: Int = to_int(x, None).unwrap() + 1;
        let extra = (n.to_f64().unwrap() * n.to_f64().unwrap() * 1.44) as i64;
        let e = mpf_erf(x, prec + extra + 10, ROUND_FAST);
        return mpf_sub(&Mpf::one(), &e, prec, rnd);
    }
    let one = Int::one() << wp as usize;
    let mut s = one.clone();
    let mut term = one;
    let mut term_prev = Int::zero();
    let xf = to_fixed(x, wp);
    let t = (2 * &xf * &xf) >> wp as usize;
    let mut k: i64 = 1;
    loop {
        term = ((&term * (2 * k - 1)) << wp as usize) / &t;
        if k > 4 && term > term_prev || term.is_zero() {
            break;
        }
        if k & 1 == 1 {
            s -= &term;
        } else {
            s += &term;
        }
        term_prev = term.clone();
        k += 1;
    }
    let s = (s << wp as usize) / sqrt_fixed(&pi_fixed(wp), wp);
    let s = from_man_exp(s, -wp, wp, ROUND_FAST);
    let z = mpf_exp(
        &mpf_neg(&mpf_mul(x, x, wp, ROUND_FAST), wp, ROUND_FAST),
        wp,
        ROUND_FAST,
    );
    mpf_div(&mpf_mul(&z, &s, wp, ROUND_FAST), x, prec, rnd).unwrap()
}

/// `2/sqrt(pi)*z * 1F1(1/2; 3/2; z2)`, made imaginary for imaginary `z`.
fn erf_series(z: &V, z2: &V) -> R<V> {
    let c = V::int(2).div(&sqrt(&V::pi())?)?;
    let h = hyper(&[V::q(1, 2)], &[V::q(3, 2)], z2, &Kw::default())?;
    let v = c * z * h;
    Ok(if z.re_().is_zero() {
        v.im_() * V::j()
    } else {
        v
    })
}

/// `ctx._erf_complex(z)`.
fn erf_complex(z: &V) -> R<V> {
    wrapped(|| {
        let z2 = square_exp_arg(z, -1, false)?;
        erf_series(z, &z2)
    })
}

/// `ctx._erfc_complex(z)`.
fn erfc_complex(z: &V) -> R<V> {
    wrapped(|| {
        let v = if z.re().gti(2) {
            let z2 = square_exp_arg(z, 1, false)?;
            let nz2 = fneg_exact(&z2);
            let e = super::elem::exp(&nz2)?.div(&sqrt(&V::pi())?)?;
            e * hyperu(&V::q(1, 2), &V::q(1, 2), &z2, &Kw::default())?
        } else {
            1 - erf_complex(z)?
        };
        Ok(if z.re_().is_zero() {
            1 + v.im_() * V::j()
        } else {
            v
        })
    })
}

/// `ctx.erf(z)`.
pub(crate) fn erf(z: &V) -> R<V> {
    let z = z.cv();
    match &z {
        V::R(x) => Ok(V::R(mpf_erf(x, super::ctx::prec(), super::ctx::RND))),
        V::C((re, im)) if im.is_zero() => Ok(V::C((
            mpf_erf(re, super::ctx::prec(), super::ctx::RND),
            Mpf::zero(),
        ))),
        // In the horizontal tails the imaginary part is exponentially
        // small. The hypergeometric erf series can lose it entirely;
        // erfc's decaying representation keeps it before subtraction
        // from the exactly real constant.
        V::C(_) if z.im_().abs().lti(1) && z.re().gti(8) => Ok(1 - erfc_complex(&z)?),
        V::C(_) if z.im_().abs().lti(1) && z.re().lti(-8) => Ok(erfc_complex(&(-z))? - 1),
        _ => erf_complex(&z),
    }
}

/// `ctx.erfc(z)`.
pub(crate) fn erfc(z: &V) -> R<V> {
    let z = z.cv();
    match &z {
        V::R(x) => Ok(V::R(mpf_erfc(x, super::ctx::prec(), super::ctx::RND))),
        V::C((re, im)) if im.is_zero() => Ok(V::C((
            mpf_erfc(re, super::ctx::prec(), super::ctx::RND),
            Mpf::zero(),
        ))),
        _ => erfc_complex(&z),
    }
}

/// `ctx.erfi(z)`.
pub(crate) fn erfi(z: &V) -> R<V> {
    let z = z.cv();
    wrapped(|| {
        if z.is_zero() {
            return Ok(z.clone());
        }
        let z2 = square_exp_arg(&z, 1, false)?;
        let c = V::int(2).div(&sqrt(&V::pi())?)? * &z;
        let v = c * hyper(&[V::q(1, 2)], &[V::q(3, 2)], &z2, &Kw::default())?;
        Ok(if z.re_().is_zero() {
            v.im_() * V::j()
        } else {
            v
        })
    })
}

/// `ctx.erfinv(x)`: real `-1 <= x <= 1` only.
pub(crate) fn erfinv(x: &V) -> R<V> {
    let x = x.cv();
    wrapped(|| {
        let xre = x.re_();
        if !xre.eq(&x) || xre.lti(-1) || xre.gti(1) {
            return value_err("erfinv(x) is defined only for -1 <= x <= 1");
        }
        let x = xre;
        if x.is_zero() {
            return Ok(x);
        }
        if x.eqi(1) {
            return Ok(V::inf());
        }
        if x.eqi(-1) {
            return Ok(V::ninf());
        }
        let a = if x.abs().lt(&V::f(0.9)) {
            V::f(0.53728) * x.pow(&V::int(3))? + V::f(0.813198) * &x
        } else {
            let d = (x.abs() - 1).pow(&V::int(2))?;
            let u = super::elem::ln(&V::int(2).div(&V::pi())?.div(&d)?)?;
            let r = sqrt(&(&u - super::elem::ln(&u)?))?;
            (sign(&x)? * r).div(&sqrt(&V::int(2))?)?
        };
        add_prec(10);
        findroot_secant(|t| Ok(erf(t)? - &x), &a)
    })
}

/// `ctx.findroot(f, x0)` with the default secant solver.
fn findroot_secant<F: Fn(&V) -> R<V>>(f: F, x0: &V) -> R<V> {
    let _g = PrecGuard::new();
    add_prec(20);
    let tol = V::eps() * 1024;
    let x0 = x0.cv();
    let fx = f(&x0)?;
    if fx.abs().eqi(0) {
        return Ok(x0);
    }
    let maxsteps = 30;
    let (mut a, mut b) = (x0.clone(), &x0 + V::f(0.25));
    let mut f0 = f(&a)?;
    let mut i = 0;
    let mut x = None;
    loop {
        let f1 = f(&b)?;
        let l = &b - &a;
        if l.is_zero() {
            break;
        }
        let s = (&f1 - &f0).div(&l)?;
        if s.is_zero() {
            break;
        }
        let nb = &b - f1.div(&s)?;
        a = b;
        b = nb;
        f0 = f1;
        let error = l.abs();
        i += 1;
        let ax = b.abs();
        let m = if V::int(1).lt(&ax) { ax } else { V::int(1) };
        x = Some(b.clone());
        if error.lt(&(&tol * &m)) || i >= maxsteps {
            break;
        }
    }
    let Some(x) = x else {
        return value_err("Could not find root using the given solver.");
    };
    if f(&x)?.abs().pow(&V::int(2))?.gt(&tol) {
        return value_err("Could not find root within given tolerance.");
    }
    Ok(x)
}
