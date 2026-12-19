//! Dense univariate polynomials over `ZZ` as plain `Vec<BigInt>`, highest
//! degree first: the handful of `densetools` transformations the
//! continued-fraction root isolation runs in its inner loops, without the
//! generic [`Coef`] dispatch.
//!
//! Each function matches its SymPy namesake (`dup_shift`, `dup_reverse`, ...)
//! including when it strips leading zeros and when it doesn't.

use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};

use bela_polys::domain::Coef;

/// A polynomial in `ZZ[x]`.
pub type ZPoly = Vec<BigInt>;

/// The `ZZ` coefficients of a `ZZ` polynomial given as [`Coef`]s.
pub fn from_coefs(f: &[Coef]) -> ZPoly {
    f.iter().map(|c| c.to_ring().as_int().clone()).collect()
}

/// `f` as [`Coef::Int`]s.
pub fn to_coefs(f: &[BigInt]) -> Vec<Coef> {
    f.iter().cloned().map(Coef::Int).collect()
}

/// `dup_strip`: drop leading zeros.
pub fn strip(mut f: ZPoly) -> ZPoly {
    let lead = f.iter().take_while(|c| c.is_zero()).count();
    f.drain(..lead);
    f
}

/// Whether `f(0) == 0` (`not dup_TC(f)`).
pub fn tc_is_zero(f: &[BigInt]) -> bool {
    f.last().is_none_or(Zero::is_zero)
}

/// `dup_reverse`: `x**n * f(1/x)`, stripped.
pub fn reverse(f: &[BigInt]) -> ZPoly {
    strip(f.iter().rev().cloned().collect())
}

/// `dup_mirror`: `f(-x)`.
pub fn mirror(f: &[BigInt]) -> ZPoly {
    let n = f.len();
    f.iter()
        .enumerate()
        .map(|(i, c)| if (n - 1 - i) % 2 == 1 { -c } else { c.clone() })
        .collect()
}

/// `dup_scale`: `f(a*x)`.
pub fn scale(f: &[BigInt], a: &BigInt) -> ZPoly {
    let mut g = f.to_vec();
    let mut b = a.clone();
    for c in g.iter_mut().rev().skip(1) {
        *c *= &b;
        b *= a;
    }
    g
}

/// `dup_shift`: `f(x + a)` (Horner's scheme, as SymPy's).
pub fn shift(f: &[BigInt], a: &BigInt) -> ZPoly {
    let mut g = f.to_vec();
    let n = g.len().saturating_sub(1);
    let unit = a.is_one();
    for i in (1..=n).rev() {
        for j in 0..i {
            let (lo, hi) = g.split_at_mut(j + 1);
            if unit {
                hi[0] += &lo[j];
            } else {
                hi[0] += a * &lo[j];
            }
        }
    }
    g
}

/// `dup_shift(f, 1)`.
pub fn shift1(f: &[BigInt]) -> ZPoly {
    shift(f, &BigInt::one())
}

/// `dup_rshift(f, 1)`: drop the constant term.
pub fn rshift1(mut f: ZPoly) -> ZPoly {
    f.pop();
    f
}

fn mul(f: &[BigInt], g: &[BigInt]) -> ZPoly {
    if f.is_empty() || g.is_empty() {
        return vec![];
    }
    let mut h = vec![BigInt::zero(); f.len() + g.len() - 1];
    for (i, a) in f.iter().enumerate() {
        if a.is_zero() {
            continue;
        }
        for (j, b) in g.iter().enumerate() {
            h[i + j] += a * b;
        }
    }
    h
}

/// `dup_transform(f, dup_strip([a, b]), dup_strip([c, d]))`:
/// `(c*x + d)**n * f((a*x + b)/(c*x + d))`, stripped.
pub fn transform(f: &[BigInt], m: &[BigInt; 4]) -> ZPoly {
    let [a, b, c, d] = m;
    if f.is_empty() {
        return vec![];
    }
    let p = strip(vec![a.clone(), b.clone()]);
    let q = strip(vec![c.clone(), d.clone()]);
    let n = f.len() - 1;
    let mut qs = vec![vec![BigInt::one()]];
    for _ in 0..n {
        let next = mul(qs.last().unwrap(), &q);
        qs.push(next);
    }
    // sum over i of f_i * p**i * q**(n - i), f_i the coefficient of x**i.
    let mut h: ZPoly = vec![];
    let mut pk = vec![BigInt::one()];
    for (i, coeff) in f.iter().rev().enumerate() {
        if !coeff.is_zero() {
            let term = mul(&pk, &qs[n - i]);
            if h.len() < term.len() {
                let pad = term.len() - h.len();
                h.splice(0..0, std::iter::repeat_n(BigInt::zero(), pad));
            }
            let off = h.len() - term.len();
            for (dst, t) in h[off..].iter_mut().zip(&term) {
                *dst += coeff * t;
            }
        }
        if i < n {
            pk = mul(&pk, &p);
        }
    }
    strip(h)
}

/// `dup_sign_variations`.
pub fn sign_variations(f: &[BigInt]) -> usize {
    let mut prev = 0i8;
    let mut n = 0;
    for c in f {
        let s: i8 = if c.is_positive() {
            1
        } else if c.is_negative() {
            -1
        } else {
            0
        };
        if s * prev < 0 {
            n += 1;
        }
        if s != 0 {
            prev = s;
        }
    }
    n
}

/// `dup_terms_gcd`: `(j, f / x**j)`.
pub fn terms_gcd(f: &[BigInt]) -> (usize, ZPoly) {
    let j = f.iter().rev().take_while(|c| c.is_zero()).count();
    if f.is_empty() || j == 0 {
        return (0, f.to_vec());
    }
    (j, f[..f.len() - j].to_vec())
}
