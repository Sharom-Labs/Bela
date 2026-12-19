//! Complex zeta functions of mpmath's `libmp/gammazeta.py`: `mpc_zeta`
//! and `mpc_altzeta` (Borwein's algorithm with the reflection formula),
//! and the fixed-point partial sums `mpc_zetasum` / `zetasum_sieved` used
//! by the Hurwitz zeta function.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::ctx::{Er, R};
use crate::elefun::*;
use crate::gammazeta::{mpc_gamma, mpf_zeta};
use crate::int::{Int, isqrt_fast, list_primes, shl, shr};
use crate::mpc::*;
use crate::mpf::*;

const F: Rnd = ROUND_FAST;

struct Kernel {
    coefficients: Vec<Int>,
    phases: Vec<(Int, Int, Int)>,
}

type Kernels = HashMap<(i64, Int, i64), Rc<Kernel>>;
thread_local! {
    static KERNELS: RefCell<Option<Kernels>> = const { RefCell::new(None) };
}

/// Reuse Borwein weights/logarithms/phases within one polylog expansion.
/// No zeta results or state survive the operation, including on errors/panics.
pub(super) struct ZetaWorkspace(bool);
impl ZetaWorkspace {
    pub(super) fn new() -> Self {
        Self(KERNELS.with_borrow_mut(|slot| {
            if slot.is_some() {
                false
            } else {
                *slot = Some(HashMap::new());
                true
            }
        }))
    }
}
impl Drop for ZetaWorkspace {
    fn drop(&mut self) {
        if self.0 {
            KERNELS.with_borrow_mut(|slot| *slot = None);
        }
    }
}

fn kernel(wp: i64, im: &Int, n: i64) -> Rc<Kernel> {
    let key = (wp, im.clone(), n);
    if let Some(found) =
        KERNELS.with_borrow(|slot| slot.as_ref().and_then(|m| m.get(&key).cloned()))
    {
        return found;
    }
    let ln2 = ln2_fixed(wp);
    let pi2 = pi_fixed(wp - 1);
    let phases = (0..n)
        .map(|k| {
            let log = log_int_fixed((k + 1) as u64, wp, Some(&ln2));
            let (re, im) = cos_sin_fixed(&shr(&(-im * &log), wp), wp, Some(&pi2));
            (log, re, im)
        })
        .collect();
    let result = Rc::new(Kernel {
        coefficients: borwein_coefficients(n),
        phases,
    });
    KERNELS.with_borrow_mut(|slot| {
        if let Some(m) = slot {
            m.insert(key, result.clone());
        }
    });
    result
}

/// `borwein_coefficients(n)`.
fn borwein_coefficients(n: i64) -> Vec<Int> {
    let mut ds = vec![Int::zero(); n as usize + 1];
    let mut d = Int::one();
    let mut s = Int::one();
    ds[0] = Int::one();
    for i in 1..=n {
        d = d * 4 * Int::from(n + i - 1) * Int::from(n - i + 1);
        d = d.div_floor(&Int::from((2 * i) * (2 * i - 1)));
        s += &d;
        ds[i as usize] = s.clone();
    }
    ds
}

fn two() -> Mpc {
    (Mpf::two(), Mpf::zero())
}

/// `mpc_zeta(s, prec, rnd, alt, force)`; `NotImplementedError` for
/// `|s| > prec` unless forced.
pub(crate) fn mpc_zeta(s: &Mpc, prec: i64, rnd: Rnd, alt: bool, force: bool) -> R<Mpc> {
    let (re, im) = s;
    if im.is_zero() {
        return Ok((mpf_zeta(re, prec, rnd, alt)?, Mpf::zero()));
    }
    if !force && mpf_gt(&mpc_abs(s, 10, F)?, &from_int(prec, 0, F)) {
        return Err(Er::NotImpl);
    }
    let mut wp = prec + 20;
    let r = mpc_sub(&mpc_one(), s, wp, F);
    let ra = mpc_abs(&r, 10, F)?;
    let pole_dist = -2 * (ra.exp.clone() + ra.bc);
    if pole_dist > wp {
        if alt {
            let q = mpf_ln2(wp, F);
            let y = mpf_mul(&q, &mpf_euler(wp, F), wp, F);
            let g = mpf_shift(&mpf_mul(&q, &q, wp, F), -1);
            let g = mpf_sub(&y, &g, 0, F);
            let z = mpc_mul_mpf(&r, &mpf_neg(&g, 0, F), wp, F);
            let z = mpc_add_mpf(&z, &q, wp, F);
            return Ok(mpc_pos(&z, prec, rnd));
        }
        let q = mpc_neg(&mpc_div(&mpc_one(), &r, wp, F)?, 0, F);
        let q = mpc_add_mpf(&q, &mpf_euler(wp, F), wp, F);
        return Ok(mpc_pos(&q, prec, rnd));
    }
    wp += crate::mpf::precision(&pole_dist.max(crate::exponent::Exponent::ZERO))?;
    if mpf_lt(re, &Mpf::zero()) {
        if alt {
            let q = mpc_sub(
                &mpc_one(),
                &mpc_pow(&two(), &mpc_sub(&mpc_one(), s, wp, F), wp, F)?,
                wp,
                F,
            );
            return Ok(mpc_mul(&mpc_zeta(s, wp, F, false, false)?, &q, prec, rnd));
        }
        let y = mpc_sub(&mpc_one(), s, 10 * wp, F);
        let a = mpc_gamma(&y, wp, F)?;
        let b = mpc_zeta(&y, wp, F, false, false)?;
        let c = mpc_sin_pi(&mpc_shift(s, -1), wp, F);
        let mag = (re.exp.clone() + re.bc).max(im.exp.clone() + im.bc);
        let wp2 = wp + crate::mpf::precision(&mag.max(crate::exponent::Exponent::ZERO))?;
        let pi = mpf_pi(wp + wp2, F);
        let pi2 = (mpf_shift(&pi, 1), Mpf::zero());
        let d = mpc_div_mpf(&mpc_pow(&pi2, s, wp2, F)?, &pi, wp2, F)?;
        let cd = mpc_mul(&c, &d, wp, F);
        let bcd = mpc_mul(&b, &cd, wp, F);
        return Ok(mpc_mul(&a, &bcd, prec, rnd));
    }
    let mut n = (wp as f64 / 2.54 + 5.0) as i64;
    n += (0.9 * to_int(im, None)?.abs().to_f64().unwrap()) as i64;
    let ref_ = to_fixed(re, wp);
    let imf = to_fixed(im, wp);
    let kernel = kernel(wp, &imf, n);
    let d = &kernel.coefficients;
    let dn = &d[n as usize];
    let (mut tre, mut tim) = (Int::zero(), Int::zero());
    let one_2wp = Int::one() << (2 * wp) as usize;
    let critical_line = *re == Mpf::half();
    let wp2 = wp + wp;
    for k in 0..n {
        let (log, wre, wim) = &kernel.phases[k as usize];
        let mut w = if critical_line {
            one_2wp.div_floor(&isqrt_fast(&shl(&Int::from(k + 1), wp2)))
        } else {
            exp_fixed(&shr(&(-&ref_ * log), wp), wp, None)
        };
        if k & 1 == 1 {
            w *= dn - &d[k as usize];
        } else {
            w *= &d[k as usize] - dn;
        }
        tre += shr(&(&w * wre), wp);
        tim += shr(&(&w * wim), wp);
    }
    let ndn = -dn;
    let tre = from_man_exp(tre.div_floor(&ndn), -wp, wp, F);
    let tim = from_man_exp(tim.div_floor(&ndn), -wp, wp, F);
    if alt {
        return Ok(mpc_pos(&(tre, tim), prec, rnd));
    }
    let q = mpc_sub(&mpc_one(), &mpc_pow(&two(), &r, wp, F)?, wp, F);
    Ok(mpc_div(&(tre, tim), &q, prec, rnd)?)
}

/// `primesieve(n)`: smallest prime factors, primes and multiplicities.
fn primesieve(n: usize) -> (Vec<u64>, Vec<u64>, Vec<u32>) {
    let mut sieve = vec![0u64; n + 1];
    let mut mult = vec![0u32; n + 1];
    let primes = list_primes(n as u64);
    for &p in &primes {
        let mut k = p as usize;
        while k <= n {
            sieve[k] = p;
            k += p as usize;
        }
    }
    for i in 2..=n {
        let p = sieve[i] as usize;
        let mut m = 1;
        let mut q = i / p;
        while q % p == 0 {
            q /= p;
            m += 1;
        }
        mult[i] = m;
    }
    (sieve, primes, mult)
}

/// `n**s` as a fixed-point complex number (the shared step of the
/// zeta sums).
#[allow(clippy::too_many_arguments)]
fn power_term(
    k: u64,
    sre: &Int,
    sim: &Int,
    critical_line: bool,
    wp: i64,
    ln2: &Int,
    pi2: &Int,
    one_2wp: &Int,
) -> (Int, Int, Int, Int, Int) {
    let log = log_int_fixed(k, wp, Some(ln2));
    let (cos, sin) = cos_sin_fixed(&shr(&(-sim * &log), wp), wp, Some(pi2));
    let u = if critical_line {
        one_2wp.div_floor(&isqrt_fast(&shl(&Int::from(k), 2 * wp)))
    } else {
        exp_fixed(&shr(&(-sre * &log), wp), wp, None)
    };
    (shr(&(&u * &cos), wp), shr(&(&u * &sin), wp), u, cos, sin)
}

/// `zetasum_sieved(critical_line, sre, sim, a, n, wp)`.
fn zetasum_sieved(
    critical_line: bool,
    sre: &Int,
    sim: &Int,
    a: u64,
    n: u64,
    wp: i64,
) -> (Int, Int) {
    let top = (a + n) as usize;
    let (sieve, primes, mult) = primesieve(top);
    let mut basic: HashMap<u64, Vec<(Int, Int)>> = HashMap::new();
    let one = Int::one() << wp as usize;
    let one_2wp = Int::one() << (2 * wp) as usize;
    let ln2 = ln2_fixed(wp);
    let pi2 = pi_fixed(wp - 1);
    for &p in &primes {
        if p * 2 > a + n {
            break;
        }
        let (pre, pim, ..) = power_term(p, sre, sim, critical_line, wp, &ln2, &pi2, &one_2wp);
        let mut v = vec![(pre.clone(), pim.clone())];
        let (mut tre, mut tim) = (pre.clone(), pim.clone());
        let mmax = (((a + n) as f64).ln() / (p as f64).ln() + 0.01) as i64;
        for _ in 1..=mmax {
            let r = shr(&(&pre * &tre - &pim * &tim), wp);
            let i = shr(&(&pim * &tre + &pre * &tim), wp);
            tre = r;
            tim = i;
            v.push((tre.clone(), tim.clone()));
        }
        basic.insert(p, v);
    }
    let (mut xre, mut xim) = (Int::zero(), Int::zero());
    if a == 1 {
        xre += &one;
    }
    for k0 in a.max(2)..=a + n {
        let mut k = k0;
        let p = sieve[k as usize];
        let (tre, tim) = if let Some(bp) = basic.get(&p) {
            let m = mult[k as usize];
            let (mut tre, mut tim) = bp[m as usize - 1].clone();
            let (mut p, mut m) = (p, m);
            loop {
                k /= p.pow(m);
                if k == 1 {
                    break;
                }
                p = sieve[k as usize];
                m = mult[k as usize];
                let (pre, pim) = &basic[&p][m as usize - 1];
                let r = shr(&(pre * &tre - pim * &tim), wp);
                let i = shr(&(pim * &tre + pre * &tim), wp);
                tre = r;
                tim = i;
            }
            (tre, tim)
        } else {
            let (tre, tim, ..) = power_term(k, sre, sim, critical_line, wp, &ln2, &pi2, &one_2wp);
            (tre, tim)
        };
        xre += tre;
        xim += tim;
    }
    (xre, xim)
}

/// `mpc_zetasum(s, a, n, [0], False, prec)`: `sum((a+k)**-s, k=0..n)`.
pub(crate) fn mpc_zetasum(s: &Mpc, a: i64, n: i64, prec: i64) -> R<Mpc> {
    let wp = prec + 10;
    let critical_line = s.0 == Mpf::half();
    let sre = to_fixed(&s.0, wp);
    let sim = to_fixed(&s.1, wp);
    if a > 0 && n > 10 {
        let (re, im) = zetasum_sieved(critical_line, &sre, &sim, a as u64, n as u64, wp);
        return Ok((
            from_man_exp(re, -wp, prec, Rnd::Nearest),
            from_man_exp(im, -wp, prec, Rnd::Nearest),
        ));
    }
    if a < 0 {
        return Err(Er::NotImpl);
    }
    if a == 0 && n >= 0 && critical_line {
        return Err(
            crate::mpf::MpError::ZeroDivisionMessage("integer division or modulo by zero").into(),
        );
    }
    // mpmath's fixed-point log_int_fixed(0) is zero: mpf_log(0)
    // produces -inf, whose zero mantissa converts to fixed-point zero.
    // Preserve that kernel behavior instead of falling back to 0**(-s),
    // which can introduce spurious cancellation/NoConvergence errors.
    let one_2wp = Int::one() << (2 * wp) as usize;
    let ln2 = ln2_fixed(wp);
    let pi2 = pi_fixed(wp - 1);
    let (mut xre, mut xim) = (Int::zero(), Int::zero());
    for w in a..=a + n {
        let (tre, tim, ..) = power_term(
            w as u64,
            &sre,
            &sim,
            critical_line,
            wp,
            &ln2,
            &pi2,
            &one_2wp,
        );
        xre += tre;
        xim += tim;
    }
    Ok((
        from_man_exp(xre, -wp, prec, Rnd::Nearest),
        from_man_exp(xim, -wp, prec, Rnd::Nearest),
    ))
}

/// `pow_fixed(x, n, wp)` (libmp gammazeta).
fn pow_fixed(x: &Int, n: i64, wp: i64) -> Int {
    if n == 1 {
        return x.clone();
    }
    let mut x = x.clone();
    let mut n = n;
    let mut y = Int::one() << wp as usize;
    while n != 0 {
        if n & 1 == 1 {
            y = shr(&(&y * &x), wp);
            n -= 1;
        }
        x = shr(&(&x * &x), wp);
        n /= 2;
    }
    y
}

/// `mpc_zetasum(s, a, n, [d], False, prec)` for one derivative `d >= 1`:
/// `(-1)**d * sum(ln(a+k)**d * (a+k)**(-s), k=0..n)`.
pub(crate) fn mpc_zetasum_derivative(s: &Mpc, a: i64, n: i64, d: i64, prec: i64) -> R<Mpc> {
    let wp = prec + 10;
    let critical_line = s.0 == Mpf::half();
    let sre = to_fixed(&s.0, wp);
    let sim = to_fixed(&s.1, wp);
    if a < 0 {
        return Err(Er::NotImpl);
    }
    if a == 0 && n >= 0 && critical_line {
        return Err(
            crate::mpf::MpError::ZeroDivisionMessage("integer division or modulo by zero").into(),
        );
    }
    // Use the same fixed-point zero-start convention as mpc_zetasum.
    let one_2wp = Int::one() << (2 * wp) as usize;
    let ln2 = ln2_fixed(wp);
    let pi2 = pi_fixed(wp - 1);
    let (mut xre, mut xim) = (Int::zero(), Int::zero());
    for w in a..=a + n {
        let (tre, tim, ..) = power_term(
            w as u64,
            &sre,
            &sim,
            critical_line,
            wp,
            &ln2,
            &pi2,
            &one_2wp,
        );
        let log = pow_fixed(&log_int_fixed(w as u64, wp, Some(&ln2)), d, wp);
        xre += shr(&(&tre * &log), wp);
        xim += shr(&(&tim * &log), wp);
    }
    if d % 2 == 1 {
        xre = -xre;
        xim = -xim;
    }
    Ok((
        from_man_exp(xre, -wp, prec, Rnd::Nearest),
        from_man_exp(xim, -wp, prec, Rnd::Nearest),
    ))
}

#[cfg(test)]
#[path = "zeta_lib/workspace_tests.rs"]
mod workspace_tests;
