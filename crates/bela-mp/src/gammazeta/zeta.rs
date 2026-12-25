use std::cell::RefCell;

use super::*;

// The Riemann zeta function at real arguments

/// The most sums kept by one `ZetaValues`.
const MOST_VALUES: usize = 4096;

thread_local! {
    static VALUES: RefCell<Option<HashMap<(Mpf, i64), Mpf>>> = const { RefCell::new(None) };
}

/// While it lives, the sums of Borwein's algorithm on this thread are kept.
/// A polylogarithm needs `zeta(s - k)` for the same `s` and `k` at each
/// point of an integral. Nothing survives the operation that opened it, so
/// the work of an operation does not depend on the ones before it.
pub struct ZetaValues(bool);

impl ZetaValues {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(VALUES.with_borrow_mut(|slot| {
            let first = slot.is_none();
            if first {
                *slot = Some(HashMap::new());
            }
            first
        }))
    }
}

impl Drop for ZetaValues {
    fn drop(&mut self) {
        if self.0 {
            VALUES.with_borrow_mut(|slot| *slot = None);
        }
    }
}

/// `borwein_sum(s, wp)`, or its value kept by a `ZetaValues`.
fn eta_value(s: &Mpf, wp: i64) -> Mpf {
    let known = VALUES.with_borrow(|slot| {
        slot.as_ref()
            .map(|values| values.get(&(s.clone(), wp)).cloned())
    });
    match known {
        None => borwein_sum(s, wp),
        Some(Some(value)) => value,
        Some(None) => {
            let stops = bela_par::work::stops();
            let value = borwein_sum(s, wp);
            if bela_par::work::stops() == stops {
                VALUES.with_borrow_mut(|slot| {
                    if let Some(values) = slot
                        && values.len() < MOST_VALUES
                    {
                        values.insert((s.clone(), wp), value.clone());
                    }
                });
            }
            value
        }
    }
}

/// The Dirichlet eta function at `s > 0`, by Borwein's algorithm.
fn borwein_sum(s: &Mpf, wp: i64) -> Mpf {
    let n = (wp as f64 / 2.54 + 5.0) as i64;
    // Each term takes a logarithm and an exponential.
    bela_par::work::charge_with(|| (8 * n * (1 + wp / 256)).unsigned_abs() as usize);
    let d = borwein_coefficients(n);
    let dn = &d[n as usize];
    let sf = to_fixed(s, wp);
    let ln2 = ln2_fixed(wp);
    let mut t = Int::zero();
    for k in 0..n {
        let u = shr(&(-&sf * log_int_fixed((k + 1) as u64, wp, Some(&ln2))), wp);
        let eman = exp_fixed(&u, wp, Some(&ln2));
        let w = (&d[k as usize] - dn) * eman;
        if k & 1 == 1 {
            t -= w;
        } else {
            t += w;
        }
    }
    let t = fdiv(&t, &(-dn));
    from_man_exp(t, -wp, wp, ROUND_FAST)
}

/// `1 - 2**(1 - s)` at precision `wp`.
fn one_minus_two_pow(s: &Mpf, wp: i64) -> MpResult<Mpf> {
    let e = mpf_sub(&Mpf::one(), s, wp, ROUND_FAST);
    let p = mpf_pow(&Mpf::two(), &e, wp, ROUND_FAST)?;
    Ok(mpf_sub(&Mpf::one(), &p, wp, ROUND_FAST))
}

/// `mpf_zeta(s, prec, rnd, alt)`: the Riemann zeta function (or, with
/// `alt`, the Dirichlet eta function) at a real `s`, by Borwein's
/// algorithm and the reflection formula.
pub fn mpf_zeta(s: &Mpf, prec: i64, rnd: Rnd, alt: bool) -> MpResult<Mpf> {
    let (sign, man, exp, bc) = (s.sign, &s.man, s.exp.clone(), s.bc);
    if man.is_zero() {
        if s.is_zero() {
            return Ok(if alt {
                Mpf::half()
            } else {
                mpf_neg(&Mpf::half(), 0, ROUND_FAST)
            });
        }
        if s.is_inf() {
            return Ok(Mpf::one());
        }
        return Ok(Mpf::nan());
    }
    let mut wp = prec + 20;
    // First term vanishes?
    if sign == 0 && (&exp.clone() + bc).to_f64() > ((wp as f64).ln() / std::f64::consts::LN_2 + 2.0)
    {
        return Ok(mpf_perturb(&Mpf::one(), alt as u8, prec, rnd));
    }
    // Negative even integers are trivial zeros, regardless of whether the
    // integer value fits a machine word. Read parity from the normalized mpf
    // before narrowing the argument for the remaining integer algorithm.
    if sign == 1 && exp > 0 {
        return Ok(Mpf::zero());
    }
    // Optimize for integer arguments
    if exp >= 0 {
        let n = to_int(s, None)?
            .to_i64()
            .ok_or(MpError::Value("zeta argument too large"))?;
        if alt {
            if *s == Mpf::one() {
                return Ok(mpf_ln2(prec, rnd));
            }
            let z = mpf_zeta_int(n, wp, negative_rnd(rnd))?;
            let q = one_minus_two_pow(s, wp)?;
            return Ok(mpf_mul(&z, &q, prec, rnd));
        }
        return mpf_zeta_int(n, prec, rnd);
    }
    // Negative: use the reflection formula
    if sign == 1 {
        if alt {
            let q = one_minus_two_pow(s, wp)?;
            return Ok(mpf_mul(&mpf_zeta(s, wp, ROUND_FAST, false)?, &q, prec, rnd));
        }
        let y = mpf_sub(&Mpf::one(), s, 10 * wp, ROUND_FAST);
        let a = mpf_gamma(&y, wp, Rnd::Down)?;
        let b = mpf_zeta(&y, wp, ROUND_FAST, false)?;
        let c = mpf_sin_pi(&mpf_shift(s, -1), wp, ROUND_FAST);
        let wp2 =
            wp + crate::mpf::precision(&(&exp.clone() + bc).max(crate::exponent::Exponent::ZERO))?;
        let pi = mpf_pi(wp + wp2, ROUND_FAST);
        let p = mpf_pow(&mpf_shift(&pi, 1), s, wp2, ROUND_FAST)?;
        let d = mpf_div(&p, &pi, wp2, ROUND_FAST)?;
        let cd = mpf_mul(&c, &d, wp, ROUND_FAST);
        let bcd = mpf_mul(&b, &cd, wp, ROUND_FAST);
        return Ok(mpf_mul(&a, &bcd, prec, rnd));
    }
    // Near pole
    let r = mpf_sub(&Mpf::one(), s, wp, ROUND_FAST);
    let ra = mpf_abs(&r, 0, ROUND_FAST);
    let pole_dist = -2 * (ra.exp.clone() + ra.bc);
    if pole_dist > wp {
        if alt {
            return Ok(mpf_ln2(prec, rnd));
        }
        let q = mpf_neg(&mpf_div(&Mpf::one(), &r, wp, ROUND_FAST)?, 0, ROUND_FAST);
        return Ok(mpf_add(&q, &mpf_euler(wp, ROUND_FAST), prec, rnd));
    }
    wp += pole_dist
        .max(crate::exponent::Exponent::ZERO)
        .to_i64()
        .expect("pole distance bounded by working precision");
    let t = eta_value(s, wp);
    if alt {
        return Ok(mpf_pos(&t, prec, rnd));
    }
    let q = one_minus_two_pow(s, wp)?;
    mpf_div(&t, &q, prec, rnd)
}
