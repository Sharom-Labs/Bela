//! Counting real roots of a polynomial over `ZZ` or `QQ` with a Sturm
//! sequence of primitive integer polynomials.
//!
//! SymPy's `dup_sturm` divides over `QQ`, where the remainders' rational
//! coefficients explode (`log_to_real` counts the roots of resultants of
//! degree `n**2`). Each element here is a positive multiple of SymPy's
//! (pseudo-remainders, sign-corrected, divided by their positive content),
//! so the signs, and the count, are the same.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use super::zpoly::{self, ZPoly};
use bela_polys::densebasic::dup_degree;
use bela_polys::domain::{Coef, Dom, PResult};
use bela_polys::sqfreetools::dup_sqf_part;

/// Highest degree first, nonzero leading coefficient.
fn primitive(mut f: ZPoly) -> ZPoly {
    let mut c = BigInt::zero();
    for x in &f {
        c = c.gcd(x);
        if c.is_one() {
            return f;
        }
    }
    if !c.is_zero() && !c.is_one() {
        for x in &mut f {
            *x /= &c;
        }
    }
    f
}

fn derivative(f: &[BigInt]) -> ZPoly {
    let n = f.len() - 1;
    f[..n]
        .iter()
        .enumerate()
        .map(|(i, c)| c * BigInt::from(n - i))
        .collect()
}

/// `lc(g)**(deg f - deg g + 1) * f mod g`, in place on a copy of `f`.
fn prem(f: &[BigInt], g: &[BigInt]) -> ZPoly {
    let (df, dg) = (f.len() - 1, g.len() - 1);
    let mut r = f.to_vec();
    let lc = &g[0];
    for i in 0..=(df - dg) {
        let c = r[i].clone();
        for x in &mut r[i..] {
            *x *= lc;
        }
        if !c.is_zero() {
            for (j, y) in g.iter().enumerate() {
                r[i + j] -= &c * y;
            }
        }
    }
    zpoly::strip(r[df - dg + 1..].to_vec())
}

/// Positive multiples of the Sturm sequence of the square-free `f`.
fn sturm(f: ZPoly) -> Vec<ZPoly> {
    let df = derivative(&f);
    let mut seq = vec![f, primitive(df)];
    loop {
        let n = seq.len();
        let (a, b) = (&seq[n - 2], &seq[n - 1]);
        if b.len() <= 1 {
            break;
        }
        // lc(b)**(delta + 1) * a = q*b + r: rem(a, b) = r / lc**(delta + 1),
        // and the next element is -rem.
        let delta = a.len() - b.len();
        let mut r = prem(a, b);
        if r.is_empty() {
            break;
        }
        let negative_multiplier = b[0].is_negative() && delta % 2 == 0;
        if !negative_multiplier {
            for x in &mut r {
                *x = -std::mem::take(x);
            }
        }
        seq.push(primitive(r));
    }
    seq
}

/// The sign of `q**deg * s(p/q)` (the sign of `s(p/q)` for `q > 0`).
fn homogeneous_sign(s: &[BigInt], p: &BigInt, q: &BigInt) -> i32 {
    // sum_{i} s[i] * p**(d - i) * q**i, with s[0] the leading coefficient.
    // Horner in p from the leading term, the i-th term times q**i.
    let mut acc = BigInt::zero();
    let mut qpow = BigInt::one();
    for c in s {
        acc = acc * p + c * &qpow;
        qpow *= q;
    }
    match acc.sign() {
        num_bigint::Sign::Plus => 1,
        num_bigint::Sign::Minus => -1,
        num_bigint::Sign::NoSign => 0,
    }
}

fn variations(signs: impl Iterator<Item = i32>) -> i64 {
    let mut prev = 0;
    let mut v = 0;
    for s in signs.filter(|&s| s != 0) {
        if prev != 0 && s != prev {
            v += 1;
        }
        prev = s;
    }
    v
}

/// `dup_count_real_roots(f, K, inf, sup)` over `ZZ` or `QQ`, or `None`
/// for other domains.
pub(crate) fn count_real_roots(
    f: &[Coef],
    k: &Dom,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
) -> Option<PResult<usize>> {
    if !matches!(k, Dom::ZZ | Dom::QQ) || dup_degree(f) <= 0 {
        return None;
    }
    Some((|| {
        let z = super::refine::to_zz(f, k, "count_real_roots")?;
        let sqf = dup_sqf_part(&zpoly::to_coefs(&z), &Dom::ZZ)?;
        let seq = sturm(primitive(zpoly::from_coefs(&sqf)));
        let at = |x: Option<&BigRational>, mirror: bool| -> i64 {
            variations(seq.iter().map(|s| match x {
                Some(x) => homogeneous_sign(s, x.numer(), x.denom()),
                None => {
                    let lc = if s[0].is_positive() { 1 } else { -1 };
                    if mirror && (s.len() - 1) % 2 == 1 {
                        -lc
                    } else {
                        lc
                    }
                }
            }))
        };
        let mut count = (at(inf, true) - at(sup, false)).unsigned_abs() as usize;
        if let Some(x) = inf
            && homogeneous_sign(&z, x.numer(), x.denom()) == 0
        {
            count += 1;
        }
        Ok(count)
    })())
}
