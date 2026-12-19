//! Exponential integrals of mpmath's `libmp/libhyper.py`: `mpf_ei`,
//! `mpc_ei`, `mpf_e1`, `mpc_e1`, `mpf_expint` and their fixed-point
//! series.

use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::ctx::{Er, R};
use crate::elefun::*;
use crate::gammazeta::mpf_gamma_int;
use crate::int::{Int, bitcount, ifac, shl, shr};
use crate::mpc::*;
use crate::mpf::*;

const F: Rnd = ROUND_FAST;

fn fdiv(a: &Int, b: &Int) -> Int {
    a.div_floor(b)
}

fn fdivi(a: &Int, b: i64) -> Int {
    a.div_floor(&Int::from(b))
}

/// `ei_taylor(x, prec)`.
fn ei_taylor(x: &Int, prec: i64) -> Int {
    let mut s = x.clone();
    let mut t = x.clone();
    let mut k: i64 = 2;
    while !t.is_zero() {
        t = fdivi(&shr(&(&t * x), prec), k);
        s += fdivi(&t, k);
        k += 1;
    }
    s
}

/// `complex_ei_taylor(zre, zim, prec)`.
fn complex_ei_taylor(zre: &Int, zim: &Int, prec: i64) -> (Int, Int) {
    let (mut sre, mut tre) = (zre.clone(), zre.clone());
    let (mut sim, mut tim) = (zim.clone(), zim.clone());
    let mut k: i64 = 2;
    while tre.abs() + tim.abs() > Int::from(5) {
        let r = shr(&fdivi(&(&tre * zre - &tim * zim), k), prec);
        let i = shr(&fdivi(&(&tre * zim + &tim * zre), k), prec);
        tre = r;
        tim = i;
        sre += fdivi(&tre, k);
        sim += fdivi(&tim, k);
        k += 1;
    }
    (sre, sim)
}

/// `ei_asymptotic(x, prec)`.
fn ei_asymptotic(x: &Int, prec: i64) -> Int {
    let one = Int::one() << prec as usize;
    let x = fdiv(&shl(&one, prec), x);
    let mut t = x.clone();
    let mut s = &one + &x;
    let mut k: i64 = 2;
    while !t.is_zero() {
        t = shr(&(k * &t * &x), prec);
        s += &t;
        k += 1;
    }
    s
}

/// `complex_ei_asymptotic(zre, zim, prec)`; `None` is `NoConvergence`.
fn complex_ei_asymptotic(zre: &Int, zim: &Int, prec: i64) -> Option<(Int, Int)> {
    let one = Int::one() << prec as usize;
    let m = shr(&(zim * zim + zre * zre), prec);
    let xre = fdiv(&shl(zre, prec), &m);
    let xim = fdiv(&shl(&-zim, prec), &m);
    let (mut tre, mut tim) = (xre.clone(), xim.clone());
    let mut sre = &one + &xre;
    let mut sim = xim.clone();
    let mut k: i64 = 2;
    while tre.abs() + tim.abs() > Int::from(1000) {
        let r = shr(&((&tre * &xre - &tim * &xim) * k), prec);
        let i = shr(&((&tre * &xim + &tim * &xre) * k), prec);
        tre = r;
        tim = i;
        sre += &tre;
        sim += &tim;
        k += 1;
        if k > prec {
            return None;
        }
    }
    Some((sre, sim))
}

/// `mpf_ei(x, prec, rnd, e1)`.
pub fn mpf_ei(x: &Mpf, prec: i64, rnd: Rnd, e1: bool) -> MpResult<Mpf> {
    let x = if e1 { mpf_neg(x, 0, F) } else { x.clone() };
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    if e1 && sign == 0 {
        if x.is_zero() {
            return Ok(Mpf::inf());
        }
        return Err(MpError::ComplexResult);
    }
    let v = if !man.is_zero() {
        let xabs = Mpf::new(0, man.clone(), exp.clone(), bc);
        let xmag = exp.clone() + bc;
        let mut wp = prec + 20;
        let mut can_use_asymp = xmag > wp;
        if !can_use_asymp {
            let xabsint = if exp >= 0 {
                shl(man, exp.clone())
            } else {
                shr(man, -exp.clone())
            };
            can_use_asymp = xabsint > Int::from((wp as f64 * 0.693) as i64 + 10);
        }
        if can_use_asymp {
            let v = if xmag > wp {
                Mpf::one()
            } else {
                from_man_exp(ei_asymptotic(&to_fixed(&x, wp), wp), -wp, 0, F)
            };
            let v = mpf_mul(&v, &mpf_exp(&x, wp, F), wp, F);
            mpf_div(&v, &x, prec, rnd)?
        } else {
            wp += 2 * to_int(&xabs, None)?.to_i64().unwrap();
            let u = to_fixed(&x, wp);
            let v = ei_taylor(&u, wp) + euler_fixed(wp);
            let t1 = from_man_exp(v, -wp, 0, F);
            let t2 = mpf_log(&xabs, wp, F)?;
            mpf_add(&t1, &t2, prec, rnd)
        }
    } else if x.is_zero() {
        Mpf::ninf()
    } else if x.is_inf() {
        Mpf::inf()
    } else if x.is_ninf() {
        Mpf::zero()
    } else {
        Mpf::nan()
    };
    Ok(if e1 { mpf_neg(&v, 0, F) } else { v })
}

/// `mpc_ei(z, prec, rnd, e1)`.
pub fn mpc_ei(z: &Mpc, prec: i64, rnd: Rnd, e1: bool) -> MpResult<Mpc> {
    let z = if e1 { mpc_neg(z, 0, F) } else { z.clone() };
    let (a, b) = (&z.0, &z.1);
    if b.is_zero() {
        if e1 {
            let x = mpf_neg(&mpf_ei(a, prec, rnd, false)?, 0, F);
            let y = if a.sign == 0 {
                mpf_neg(&mpf_pi(prec, rnd), 0, F)
            } else {
                Mpf::zero()
            };
            return Ok((x, y));
        }
        return Ok((mpf_ei(a, prec, rnd, false)?, Mpf::zero()));
    }
    if !a.is_zero() && (a.man.is_zero() || b.man.is_zero()) {
        return Ok((Mpf::nan(), Mpf::nan()));
    }
    let mut wp = prec + 40;
    let amag = a.exp.clone() + a.bc;
    let bmag = b.exp.clone() + b.bc;
    let zmag = amag.clone().max(bmag.clone());
    let mut can_use_asymp = zmag > wp;
    if !can_use_asymp {
        let zabsint = to_int(a, None)?.abs() + to_int(b, None)?.abs();
        can_use_asymp = zabsint > Int::from((wp as f64 * 0.693) as i64 + 20);
    }
    if can_use_asymp {
        let v = if zmag > wp {
            Some((Mpf::one(), Mpf::zero()))
        } else {
            let zre = to_fixed(a, wp);
            let zim = to_fixed(b, wp);
            complex_ei_asymptotic(&zre, &zim, wp)
                .map(|(vre, vim)| (from_man_exp(vre, -wp, 0, F), from_man_exp(vim, -wp, 0, F)))
        };
        if let Some(v) = v {
            let v = mpc_mul(&v, &mpc_exp(&z, wp, F), wp, F);
            let v = mpc_div(&v, &z, wp, F)?;
            if e1 {
                return Ok(mpc_neg(&v, prec, rnd));
            }
            let (x, y) = v;
            let pi = mpf_pi(wp, F);
            return Ok(if b.sign == 1 {
                (mpf_pos(&x, prec, rnd), mpf_sub(&y, &pi, prec, rnd))
            } else {
                (mpf_pos(&x, prec, rnd), mpf_add(&y, &pi, prec, rnd))
            });
        }
    }
    wp += 2 * to_int(&mpc_abs(&z, 5, F)?, None)?.to_i64().unwrap();
    let zre = to_fixed(a, wp);
    let zim = to_fixed(b, wp);
    let (mut vre, vim) = complex_ei_taylor(&zre, &zim, wp);
    vre += euler_fixed(wp);
    let v = (from_man_exp(vre, -wp, 0, F), from_man_exp(vim, -wp, 0, F));
    let u = if e1 {
        mpc_log(&mpc_neg(&z, 0, F), wp, F)?
    } else {
        mpc_log(&z, wp, F)?
    };
    let v = mpc_add(&v, &u, prec, rnd);
    Ok(if e1 { mpc_neg(&v, 0, F) } else { v })
}

/// `mpf_e1(x, prec, rnd)`.
pub fn mpf_e1(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_ei(x, prec, rnd, true)
}

/// `mpc_e1(z, prec, rnd)`.
pub fn mpc_e1(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    mpc_ei(z, prec, rnd, true)
}

/// `mpf_expint(n, x, prec, rnd, gamma)`: `E_n(x)` (or `Gamma(n, x)` with
/// `gamma`), real part and optional imaginary branch-cut term.
pub(crate) fn mpf_expint(
    n: i64,
    x: &Mpf,
    prec: i64,
    rnd: Rnd,
    gamma: bool,
) -> R<(Mpf, Option<Mpf>)> {
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    if man.is_zero() {
        if gamma {
            if x.is_zero() {
                if n <= 0 {
                    return Ok((Mpf::inf(), None));
                }
                return Ok((mpf_gamma_int(n, prec, rnd)?, None));
            }
            if x.is_inf() {
                return Ok((Mpf::zero(), None));
            }
            return Ok((Mpf::nan(), Some(Mpf::nan())));
        }
        if x.is_zero() {
            if n > 1 {
                return Ok((
                    from_rational(&Int::one(), &Int::from(n - 1), prec, rnd)?,
                    None,
                ));
            }
            return Ok((Mpf::inf(), None));
        }
        if x.is_inf() {
            return Ok((Mpf::zero(), None));
        }
        return Ok((Mpf::nan(), Some(Mpf::nan())));
    }
    let n_orig = n;
    let n = if gamma { 1 - n } else { n };
    let wp = prec + 20;
    let xmag = exp.clone() + bc;
    if xmag < -10 {
        return Err(Er::NotImpl);
    }
    let nmag = bitcount(&Int::from(n));
    let have_imag = n > 0 && sign == 1;
    let negx = mpf_neg(x, 0, F);
    let re = if n == 0 || 2 * nmag - &xmag < -wp {
        let v = mpf_exp(&negx, wp, F);
        if gamma {
            mpf_mul(
                &v,
                &mpf_pow_int(x, &Int::from(n_orig - 1), wp, F)?,
                prec,
                rnd,
            )
        } else {
            mpf_div(&v, x, prec, rnd)?
        }
    } else {
        let mut can_use_asymptotic = -3 * wp < n && n <= 0;
        if !can_use_asymptotic {
            let xi = to_int(x, None)?.abs().to_i64().unwrap_or(i64::MAX / 4);
            let m = (1i64.max(xi - n)).min(2 * wp);
            let siz = -n * nmag + (m + n) * bitcount(&Int::from(m + n))
                - m * xmag.clone()
                - (144 * m).div_euclid(100);
            let tol = -wp - 10;
            can_use_asymptotic = siz < tol;
        }
        if can_use_asymptotic {
            let r = fdiv(&shl(&-Int::one(), wp + wp), &to_fixed(x, wp));
            let mut m = n;
            let mut t = &r * m;
            let mut s = Int::one() << wp as usize;
            while m != 0 && !t.is_zero() {
                s += &t;
                m += 1;
                t = shr(&(m * &r * &t), wp);
            }
            let v = mpf_exp(&negx, wp, F);
            let v = if gamma {
                mpf_mul(&v, &mpf_pow_int(x, &Int::from(n_orig - 1), wp, F)?, wp, F)
            } else {
                mpf_div(&v, x, wp, F)?
            };
            mpf_mul(&v, &from_man_exp(s, -wp, 0, F), prec, rnd)
        } else if n == 1 {
            mpf_neg(&mpf_ei(&negx, prec, rnd, false)?, 0, F)
        } else if n > 0 && n < 3 * wp {
            let mut t1 = mpf_neg(&mpf_ei(&negx, wp, F, false)?, 0, F);
            if gamma {
                if n_orig & 1 == 1 {
                    t1 = mpf_neg(&t1, 0, F);
                }
            } else {
                t1 = mpf_mul(&t1, &mpf_pow_int(&negx, &Int::from(n - 1), wp, F)?, wp, F);
            }
            let r = to_fixed(x, wp);
            let mut t = r.clone();
            let nn = (n - 1) as usize;
            let mut facs = vec![Int::one(); nn];
            for k in 1..nn {
                facs[k] = &facs[k - 1] * k;
            }
            facs.reverse();
            let mut s = shl(&facs[0], wp);
            for (k, f) in facs.iter().enumerate().skip(1) {
                if k & 1 == 1 {
                    s -= f * &t;
                } else {
                    s += f * &t;
                }
                t = shr(&(&t * &r), wp);
            }
            let t2 = from_man_exp(s, -wp, wp, F);
            let mut t2 = mpf_mul(&t2, &mpf_exp(&negx, wp, F), 0, F);
            if gamma {
                t2 = mpf_mul(&t2, &mpf_pow_int(x, &Int::from(n_orig), wp, F)?, wp, F);
            }
            let rr = mpf_add(&t1, &t2, 0, F);
            mpf_div(&rr, &from_int(ifac((n - 1) as u64), 0, F), prec, rnd)?
        } else {
            return Err(Er::NotImpl);
        }
    };
    if have_imag {
        let m = from_int(-ifac((n - 1) as u64), 0, F);
        let im = if gamma {
            let im = mpf_div(&mpf_pi(wp, F), &m, prec, rnd)?;
            if n_orig & 1 == 1 {
                mpf_neg(&im, 0, F)
            } else {
                im
            }
        } else {
            let num = mpf_mul(
                &mpf_pi(wp, F),
                &mpf_pow_int(&negx, &Int::from(n_orig - 1), wp, F)?,
                wp,
                F,
            );
            mpf_div(&num, &m, prec, rnd)?
        };
        return Ok((re, Some(im)));
    }
    Ok((re, None))
}
