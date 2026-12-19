//! The linear factors of a square-free integer polynomial, found before
//! Zassenhaus.
//!
//! Zassenhaus lifts every modular factor to `p**l` above the Mignotte
//! bound of the whole polynomial: for the degree-128 resultants of
//! `log_to_real`, which split into 128 linear factors, that is most of
//! the cost of `integrate`. A rational root `a/b` (`b | lc`) needs far
//! less: `lc*a/b` is an integer of size at most `lc + |f|_inf` (Cauchy's
//! bound), so each simple root modulo `p` is lifted by Newton's iteration
//! only past twice that, and a candidate is accepted when it divides `f`
//! exactly. The factorization into primitive irreducibles with positive
//! leading coefficients is unique, so the linear factors found here plus
//! Zassenhaus' factors of the cofactor are exactly Zassenhaus' factors of
//! `f` (their order differs; callers sort).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};

use super::{Dup, ZZ, cz, z};
use crate::densearith::dup_rr_div;
use crate::densebasic::dup_lc;
use crate::domain::{Coef, PResult};
use crate::galoistools::{
    Gf, gf_edf_zassenhaus, gf_from_int_poly, gf_gcd, gf_pow_mod, gf_sqf_p, gf_sub,
};
use crate::primes::{isprime_u64, log2_big};

/// The smallest prime past which no square-free reduction is looked for.
const PRIME_LIMIT: u64 = 1 << 16;

/// `d**-1 mod m`.
fn mod_inverse(d: &BigInt, m: &BigInt) -> Option<BigInt> {
    let e = d.extended_gcd(m);
    e.gcd.is_one().then(|| e.x.mod_floor(m))
}

/// `f(r) mod m` by Horner's rule.
fn eval_mod(f: &[BigInt], r: &BigInt, m: &BigInt) -> BigInt {
    let mut acc = BigInt::zero();
    for c in f {
        acc = (acc * r + c).mod_floor(m);
    }
    acc
}

pub(super) struct SquarefreeImage {
    p: u64,
    coeffs: Gf,
}

/// An image proving that `f` is square-free: the first square-free
/// reduction among the first few primes not dividing its leading term.
/// Keep the coefficients and prime for the subsequent linear-factor search.
pub(super) fn squarefree_modulo_small_prime(f: &[Coef]) -> PResult<Option<SquarefreeImage>> {
    let lc = z(&dup_lc(f, &ZZ)).clone();
    let mut tried = 0;
    let mut p = 3;
    while tried < 8 && p < PRIME_LIMIT {
        if isprime_u64(p) && !lc.mod_floor(&BigInt::from(p)).is_zero() {
            tried += 1;
            let coeffs = gf_from_int_poly(f, p);
            if gf_sqf_p(&coeffs, p)? {
                return Ok(Some(SquarefreeImage { p, coeffs }));
            }
        }
        p += 2;
    }
    Ok(None)
}

/// `a/b` with `a = b*r (mod m)` and `|a|, b` below `sqrt(m)/2**21`, if any
/// (the headroom makes an accidental reconstruction unlikely).
fn rational_reconstruction(r: &BigInt, m: &BigInt) -> Option<(BigInt, BigInt)> {
    let limit: BigInt = num_integer::Roots::sqrt(m) >> 21;
    if limit.is_zero() {
        return None;
    }
    let (mut r0, mut s0) = (m.clone(), BigInt::zero());
    let (mut r1, mut s1) = (r.clone(), BigInt::one());
    while r1 > limit {
        let q = &r0 / &r1;
        let r2 = &r0 - &q * &r1;
        let s2 = &s0 - &q * &s1;
        (r0, s0, r1, s1) = (r1, s1, r2, s2);
    }
    if s1.is_zero() || s1.abs() > limit {
        return None;
    }
    let (a, b) = if s1.is_negative() {
        (-r1, -s1)
    } else {
        (r1, s1)
    };
    a.gcd(&b).is_one().then_some((a, b))
}

/// A prime `p` not dividing `lc` with `f mod p` square-free, and the roots
/// of `f mod p` (none when `f` has no root modulo `p`).
fn modular_roots(f: &[Coef], lc: &BigInt) -> PResult<Option<(u64, Vec<u64>)>> {
    let mut p = 3;
    while p < PRIME_LIMIT {
        if isprime_u64(p) && !lc.mod_floor(&BigInt::from(p)).is_zero() {
            let ff = gf_from_int_poly(f, p);
            if gf_sqf_p(&ff, p)? {
                return Ok(Some(roots_at_prime(SquarefreeImage { p, coeffs: ff })?));
            }
        }
        p += 2;
    }
    Ok(None)
}

fn roots_at_prime(image: SquarefreeImage) -> PResult<(u64, Vec<u64>)> {
    let SquarefreeImage { p, coeffs } = image;
    // The product of the linear factors: gcd(f, x**p - x).
    let xp = gf_pow_mod(&[1, 0], p, &coeffs, p)?;
    let lin = gf_gcd(&coeffs, &gf_sub(&xp, &[1, 0], p), p)?;
    let roots = if lin.len() <= 1 {
        vec![]
    } else {
        gf_edf_zassenhaus(&lin, 1, p)?
            .into_iter()
            .map(|g| (p - g[1] % p) % p)
            .collect()
    };
    Ok((p, roots))
}

/// Divide by `x - root` without domain dispatch or division by the
/// leading coefficient 1. A nonzero Horner remainder rejects the root.
fn divide_integer_root(f: &[Coef], root: &BigInt) -> Option<Dup> {
    let (last, rest) = f.split_last()?;
    let (first, rest) = rest.split_first()?;
    let mut q: Dup = Vec::with_capacity(f.len() - 1);
    q.push(first.clone());
    let mut acc = z(first).clone();
    for coefficient in rest {
        acc = acc * root + z(coefficient);
        q.push(cz(acc.clone()));
    }
    (acc * root + z(last)).is_zero().then_some(q)
}

/// The primitive linear factors (positive leading coefficients) of the
/// square-free, primitive `f` with positive leading coefficient, and
/// their cofactor; `None` when `f` has no linear factor or no suitable
/// prime turned up.
pub(super) fn dup_zz_linear_factors(
    f: &[Coef],
    image: Option<SquarefreeImage>,
) -> PResult<Option<(Vec<Dup>, Dup)>> {
    let lc = z(&dup_lc(f, &ZZ)).clone();
    let (p, roots) = match image {
        Some(image) => roots_at_prime(image)?,
        None => match modular_roots(f, &lc)? {
            Some(result) => result,
            None => return Ok(None),
        },
    };
    if roots.is_empty() {
        return Ok(None);
    }
    let coeffs: Vec<BigInt> = f.iter().map(|c| z(c).clone()).collect();
    let n = coeffs.len() - 1;
    let deriv: Vec<BigInt> = coeffs[..n]
        .iter()
        .enumerate()
        .map(|(i, c)| c * BigInt::from(n - i))
        .collect();
    // |lc*a/b| <= lc*B for every root a/b, B Fujiwara's root bound
    // 2*max_k |c_k/lc|**(1/k) (rounded up to a power of two, with a bit
    // to spare for the floating-point logarithms).
    let lc_bits = log2_big(&lc);
    let root_bits = coeffs[1..]
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_zero())
        .map(|(i, c)| (log2_big(&c.abs()) - lc_bits) / (i + 1) as f64)
        .fold(0.0f64, f64::max);
    let bits = (lc_bits + root_bits).ceil() as u64 + 3;
    let bound = BigInt::one() << bits;
    let mut cofactor = f.to_vec();
    let mut linear = vec![];
    // Divide `cofactor` by `b*x - a` if it is a factor (rational root
    // theorem first: `b | lc`, `a | tc`).
    let mut divide = |cofactor: &mut Dup, a: BigInt, b: BigInt| -> PResult<bool> {
        let tc = z(cofactor.last().unwrap());
        let lcc = z(&cofactor[0]);
        let monic = b.is_one();
        if (!monic && !lcc.mod_floor(&b).is_zero())
            || (a.is_zero() != tc.is_zero())
            || (!a.is_zero() && !tc.mod_floor(&a.abs()).is_zero())
        {
            return Ok(false);
        }
        if monic {
            let Some(quo) = divide_integer_root(cofactor, &a) else {
                return Ok(false);
            };
            *cofactor = quo;
            linear.push(vec![cz(b), cz(-a)]);
            return Ok(true);
        }
        let candidate = vec![cz(b), cz(-a)];
        let (quo, rem) = dup_rr_div(cofactor, &candidate, &ZZ)?;
        if !rem.is_empty() {
            return Ok(false);
        }
        *cofactor = quo;
        linear.push(candidate);
        Ok(true)
    };
    for r0 in roots {
        let (mut m, mut r) = (BigInt::from(p), BigInt::from(r0));
        // Newton's iteration doubles the p-adic precision; a root whose
        // numerator and denominator are small shows up by rational
        // reconstruction long before the worst-case bound.
        let mut reconstruct = true;
        while m <= bound {
            m = &m * &m;
            let d = eval_mod(&deriv, &r, &m);
            let Some(s) = mod_inverse(&d, &m) else {
                // Not a simple root after all (cannot happen for a
                // square-free reduction); leave everything to Zassenhaus.
                return Ok(None);
            };
            r = (&r - eval_mod(&coeffs, &r, &m) * s).mod_floor(&m);
            if reconstruct && let Some((a, b)) = rational_reconstruction(&r, &m) {
                if divide(&mut cofactor, a, b)? {
                    break;
                }
                reconstruct = false;
            }
        }
        if m > bound {
            let mut c = (&lc * &r).mod_floor(&m);
            if c > (&m >> 1) {
                c -= &m;
            }
            let g = lc.gcd(&c);
            divide(&mut cofactor, &c / &g, &lc / &g)?;
        }
    }
    if linear.is_empty() {
        return Ok(None);
    }
    Ok(Some((linear, cofactor)))
}
