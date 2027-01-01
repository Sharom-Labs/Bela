//! Products of dense polynomials over `ZZ`, exact like the schoolbook
//! `dup_mul` but without its per-term allocations: coefficients that fit
//! (with the column sums) in an `i128` multiply in machine words, larger
//! ones by Kronecker substitution, where the polynomials become integers
//! `F(2^s)`, `G(2^s)` with slots `s` wide enough for every coefficient of
//! the product, one big-integer product (num-bigint's Toom-3, or
//! transforms for huge operands) and the slots read back.

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{Signed as _, ToPrimitive as _, Zero as _};

/// `f g` for coefficient slices, lowest degree last (SymPy's dense order).
pub(crate) fn zz_mul(f: &[&BigInt], g: &[&BigInt]) -> Vec<BigInt> {
    #[cfg(any(test, feature = "factor-test-support"))]
    let _stage = crate::factor_profile::span("arithmetic.poly_mul");
    if f.is_empty() || g.is_empty() {
        return vec![];
    }
    let size = |coeffs: &[&BigInt]| {
        coeffs.iter().fold((0, 0usize), |(max, nonzero), c| {
            let bits = c.bits();
            (max.max(bits), nonzero + usize::from(bits != 0))
        })
    };
    let (bf, nf) = size(f);
    let (bg, ng) = size(g);
    let terms = f.len().min(g.len()) as u64;
    let column_bits = bf + bg + 64 - terms.leading_zeros() as u64;
    if column_bits < 127 {
        let span = f.len().saturating_add(g.len());
        let sparse_work = span.saturating_add(nf.saturating_mul(ng));
        if sparse_work < f.len().saturating_mul(g.len()) / 8 {
            // High-degree resultants can have only a handful of terms.
            // Count the scans as well as the nonzero coefficient products.
            charge_short(sparse_work, 1);
            return small_sparse_mul(f, g);
        }
        charge_short(f.len(), g.len());
        return small_mul(f, g);
    }
    // Two passes over all the words, at least.
    let words = (f.len() + g.len()) as u64 * column_bits / 64;
    bela_par::work::charge((words >> 4) as usize);
    crate::domain::arith::before_long(64 * words);
    if terms < 4 {
        return schoolbook(f, g);
    }
    kronecker(f, g, column_bits + 1)
}

/// Count a product of polynomials with `m` and `n` coefficients in machine
/// words, or for `n` = 1 a sum with `m` of them. Sixteen steps take about the
/// time of one product of [`crate::domain::Dom::mul`], and so does the
/// allocation around them.
#[inline(always)]
pub(crate) fn charge_short(m: usize, n: usize) {
    bela_par::work::charge_with(|| 1 + (m.saturating_mul(n) >> 4));
}

fn small_mul(f: &[&BigInt], g: &[&BigInt]) -> Vec<BigInt> {
    let fs: Vec<i128> = f.iter().map(|c| c.to_i128().expect("fits")).collect();
    let gs: Vec<i128> = g.iter().map(|c| c.to_i128().expect("fits")).collect();
    let mut h = vec![0i128; f.len() + g.len() - 1];
    for (i, &a) in fs.iter().enumerate() {
        if a == 0 {
            continue;
        }
        for (j, &b) in gs.iter().enumerate() {
            h[i + j] += a * b;
        }
    }
    h.into_iter().map(BigInt::from).collect()
}

fn small_sparse_mul(f: &[&BigInt], g: &[&BigInt]) -> Vec<BigInt> {
    fn nonzero(coeffs: &[&BigInt]) -> Vec<(usize, i128)> {
        coeffs
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(i, c)| (i, c.to_i128().expect("fits")))
            .collect()
    }
    let mut h = vec![0i128; f.len() + g.len() - 1];
    let right = nonzero(g);
    for (i, a) in nonzero(f) {
        for &(j, b) in &right {
            h[i + j] += a * b;
        }
    }
    h.into_iter().map(BigInt::from).collect()
}

fn schoolbook(f: &[&BigInt], g: &[&BigInt]) -> Vec<BigInt> {
    let mut h = vec![BigInt::zero(); f.len() + g.len() - 1];
    for (i, a) in f.iter().enumerate() {
        if a.is_zero() {
            continue;
        }
        for (j, b) in g.iter().enumerate() {
            h[i + j] += *a * *b;
        }
    }
    h
}

/// `F(2^s)` for coefficients below `2^(s-1)` in magnitude.
fn pack(f: &[&BigInt], s: u64) -> BigInt {
    let total = s as usize * f.len();
    let words = total.div_ceil(64) + 1;
    let mut pos = vec![0u64; words];
    let mut neg = vec![0u64; words];
    // f is highest degree first: f[len-1] sits in slot 0.
    for (k, c) in f.iter().rev().enumerate() {
        let target = match c.sign() {
            Sign::Plus => &mut pos,
            Sign::Minus => &mut neg,
            Sign::NoSign => continue,
        };
        let offset = k as u64 * s;
        let (w0, b0) = ((offset / 64) as usize, (offset % 64) as u32);
        for (i, d) in c.magnitude().iter_u64_digits().enumerate() {
            target[w0 + i] |= d << b0;
            if b0 != 0 {
                target[w0 + i + 1] |= d >> (64 - b0);
            }
        }
    }
    BigInt::from_biguint(Sign::Plus, from_words(&pos))
        - BigInt::from_biguint(Sign::Plus, from_words(&neg))
}

fn from_words(v: &[u64]) -> BigUint {
    let mut digits = Vec::with_capacity(v.len() * 2);
    for &w in v {
        digits.push(w as u32);
        digits.push((w >> 32) as u32);
    }
    BigUint::new(digits)
}

/// The `s`-bit field of `words` at bit `offset`, as words.
fn field(words: &[u64], offset: u64, s: u64) -> Vec<u64> {
    let n = s.div_ceil(64) as usize;
    let (w0, b0) = ((offset / 64) as usize, (offset % 64) as u32);
    let get = |i: usize| words.get(i).copied().unwrap_or(0);
    let mut out = vec![0u64; n];
    for (i, o) in out.iter_mut().enumerate() {
        let lo = get(w0 + i) >> b0;
        let hi = if b0 == 0 {
            0
        } else {
            get(w0 + i + 1) << (64 - b0)
        };
        *o = lo | hi;
    }
    let extra = n as u64 * 64 - s;
    if extra > 0 {
        let last = n - 1;
        out[last] &= u64::MAX >> extra;
    }
    out
}

fn kronecker(f: &[&BigInt], g: &[&BigInt], s: u64) -> Vec<BigInt> {
    let fv = pack(f, s);
    let gv = pack(g, s);
    let prod = mul_signed(&fv, &gv);
    let negative = prod.is_negative();
    let words: Vec<u64> = prod.magnitude().iter_u64_digits().collect();
    let len = f.len() + g.len() - 1;
    let half = BigUint::from(1u32) << (s - 1);
    let full = BigUint::from(1u32) << s;
    let mut out = Vec::with_capacity(len);
    let mut borrow = false;
    // Balanced digits: a field d at or above 2^(s-1) is d - 2^s, borrowing
    // one from the next slot.
    for k in 0..len {
        let mut d = from_words(&field(&words, k as u64 * s, s));
        if borrow {
            d += 1u32;
        }
        let c = if d >= half {
            borrow = true;
            BigInt::from_biguint(Sign::Minus, &full - d)
        } else {
            borrow = false;
            BigInt::from_biguint(Sign::Plus, d)
        };
        out.push(if negative { -c } else { c });
    }
    out.reverse();
    out
}

fn mul_signed(a: &BigInt, b: &BigInt) -> BigInt {
    let sign = a.sign() * b.sign();
    if sign == Sign::NoSign {
        return BigInt::zero();
    }
    BigInt::from_biguint(sign, bela_mp::bigprod::mul(a.magnitude(), b.magnitude()))
}

#[cfg(test)]
#[path = "zzmul/tests.rs"]
mod tests;
