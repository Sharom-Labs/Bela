//! Modular exponentiation for multi-word moduli: Montgomery arithmetic on
//! 64-bit limbs with a dedicated squaring and a sliding window, all in
//! preallocated buffers. Even moduli `2^k q` split by the CRT into an odd
//! Montgomery part and a power of two worked with truncated products.
//!
//! num-bigint's own `modpow` allocates two vectors per product, never
//! squares specially and, for even moduli, divides after every product.

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

/// `x.pow_mod(e, m)`: [`modpow_bigint`] as a method, in place of
/// num-bigint's `modpow`.
pub trait PowMod {
    fn pow_mod(&self, e: &BigInt, m: &BigInt) -> BigInt;
}

impl PowMod for BigInt {
    #[inline]
    fn pow_mod(&self, e: &BigInt, m: &BigInt) -> BigInt {
        modpow_bigint(self, e, m)
    }
}

/// `BigInt::modpow` (a result in `[0, m)` for `m > 0`, `e >= 0`), through
/// [`modpow_biguint`]; other signs keep num-bigint's behavior.
pub fn modpow_bigint(b: &BigInt, e: &BigInt, m: &BigInt) -> BigInt {
    if !m.is_positive() || e.is_negative() {
        return b.modpow(e, m);
    }
    let (m, e) = (m.magnitude(), e.magnitude());
    let r = if b.is_negative() {
        let x = b.magnitude() % m;
        let r = modpow_biguint(&x, e, m);
        // (-x)^e is x^e for even e and -(x^e) for odd e.
        if e.bit(0) && !r.is_zero() { m - r } else { r }
    } else {
        modpow_biguint(b.magnitude(), e, m)
    };
    BigInt::from_biguint(Sign::Plus, r)
}

/// `x^e mod m`, for any `m > 0`.
pub fn modpow_biguint(x: &BigUint, e: &BigUint, m: &BigUint) -> BigUint {
    assert!(!m.is_zero(), "attempt to calculate with zero modulus!");
    if m.is_one() {
        return BigUint::zero();
    }
    if e.is_zero() {
        return BigUint::one();
    }
    if m.bits() <= 64 {
        let m64 = m.iter_u64_digits().next().unwrap_or(0);
        let x64 = (x % m).iter_u64_digits().next().unwrap_or(0);
        return BigUint::from(pow_u64(x64, e, m64));
    }
    let k = m.trailing_zeros().unwrap_or(0);
    if k == 0 {
        return Odd::new(m).pow(x, e);
    }
    let q = m >> k;
    let low = pow_mod_2k(x, e, k);
    if q.is_one() {
        return low;
    }
    // CRT: r = a + q * ((low - a) * q^-1 mod 2^k), with a = x^e mod q.
    let a = if q.bits() <= 64 {
        let q64 = q.iter_u64_digits().next().unwrap_or(0);
        let x64 = (x % &q).iter_u64_digits().next().unwrap_or(0);
        BigUint::from(pow_u64(x64, e, q64))
    } else {
        Odd::new(&q).pow(x, e)
    };
    let mask = (BigUint::one() << k) - 1u32;
    let qinv = inv_odd_mod_2k(&q, k);
    // (low - a) mod 2^k, computed as (low + 2^k - (a mod 2^k)) & mask.
    let a_low = &a & &mask;
    let diff = ((&low + &mask + 1u32) - a_low) & &mask;
    let t = (diff * qinv) & &mask;
    a + q * t
}

/// `x^e mod q` for a one-word `q > 1` and `x < q`, by binary powering.
fn pow_u64(x: u64, e: &BigUint, q: u64) -> u64 {
    let w = super::WordModulus::new(q);
    if let Some(e) = e.to_u64() {
        return w.pow(x, e);
    }
    let mul = |a: u64, b: u64| w.mul(a, b);
    let mut r = 1 % q;
    let mut b = x % q;
    for i in 0..e.bits() {
        if e.bit(i) {
            r = mul(r, b);
        }
        b = mul(b, b);
    }
    r
}

/// `q^-1 mod 2^k` for odd `q`, by Newton's iteration `y <- y (2 - q y)`.
fn inv_odd_mod_2k(q: &BigUint, k: u64) -> BigUint {
    let mask = (BigUint::one() << k) - 1u32;
    let q = q & &mask;
    // q q = 1 mod 8: q is its own inverse to three bits.
    let mut y = q.clone();
    let mut bits = 3u64;
    // 2^k + 2 - q y stays nonnegative and is 2 - q y mod 2^k.
    let two = (BigUint::one() << k) + 2u32;
    while bits < k {
        bits *= 2;
        let qy = (&q * &y) & &mask;
        y = (&y * (&two - qy)) & &mask;
    }
    y & mask
}

/// `x^e mod 2^k` by square-and-multiply on truncated products.
fn pow_mod_2k(x: &BigUint, e: &BigUint, k: u64) -> BigUint {
    let mask = (BigUint::one() << k) - 1u32;
    let mut b = x & &mask;
    if b.is_zero() {
        return BigUint::zero();
    }
    let mut r = BigUint::one();
    let n = e.bits();
    // Odd powers of an even base vanish once their 2-adic valuation
    // reaches k; the loop is still bounded by the exponent's bits.
    for i in 0..n {
        if e.bit(i) {
            r = (&r * &b) & &mask;
        }
        if i + 1 < n {
            b = (&b * &b) & &mask;
            if b.is_zero() {
                // Every remaining set bit multiplies by zero.
                if (i + 1..n).any(|j| e.bit(j)) {
                    return BigUint::zero();
                }
                break;
            }
        }
    }
    r & mask
}

/// An odd modulus of one or more words in Montgomery form, `R = 2^(64 n)`.
pub(super) struct Odd {
    pub(super) m: Vec<u64>,
    /// `-m^-1 mod 2^64`.
    minv: u64,
    /// `R^2 mod m`.
    pub(super) rr: Vec<u64>,
}

impl Odd {
    pub(super) fn new(m: &BigUint) -> Odd {
        let limbs: Vec<u64> = m.iter_u64_digits().collect();
        let n = limbs.len();
        let mut inv = 1u64;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(limbs[0].wrapping_mul(inv)));
        }
        let rr = (BigUint::one() << (128 * n)) % m;
        Odd {
            minv: inv.wrapping_neg(),
            rr: to_limbs(&rr, n),
            m: limbs,
        }
    }

    pub(super) fn n(&self) -> usize {
        self.m.len()
    }

    /// `out = a b R^-1 mod m` for `a, b < m`, using `t` (`2 n + 1` words).
    pub(super) fn mul(&self, out: &mut [u64], a: &[u64], b: &[u64], t: &mut [u64]) {
        mul_full(t, a, b, self.n());
        self.redc(out, t);
    }

    /// `out = a^2 R^-1 mod m`, using `t` (`2 n + 1` words).
    pub(super) fn sqr(&self, out: &mut [u64], a: &[u64], t: &mut [u64]) {
        sqr_full(t, a, self.n());
        self.redc(out, t);
    }

    /// Montgomery reduction of the `2 n`-word `t < m R` into `out < m`.
    fn redc(&self, out: &mut [u64], t: &mut [u64]) {
        let n = self.n();
        t[2 * n] = 0;
        for i in 0..n {
            let u = t[i].wrapping_mul(self.minv);
            let mut c = add_mul(&mut t[i..i + n], &self.m, u);
            // Propagate the carry through the upper words.
            let mut k = i + n;
            while c != 0 {
                let (s, o) = t[k].overflowing_add(c);
                t[k] = s;
                c = o as u64;
                k += 1;
            }
        }
        // The result t[n..2n] (+ t[2n] * R) is < 2m: subtract m once if due.
        let hi = &t[n..=2 * n];
        if hi[n] != 0 || !less(&hi[..n], &self.m) {
            let mut borrow = 0u64;
            for j in 0..n {
                let (d1, o1) = hi[j].overflowing_sub(self.m[j]);
                let (d2, o2) = d1.overflowing_sub(borrow);
                out[j] = d2;
                borrow = (o1 | o2) as u64;
            }
        } else {
            out[..n].copy_from_slice(&hi[..n]);
        }
    }

    pub(super) fn pow(&self, x: &BigUint, e: &BigUint) -> BigUint {
        let n = self.n();
        let mut t = vec![0u64; 2 * n + 1];
        let modulus = from_limbs(&self.m);
        let xr = if x.bits() > 64 * n as u64 || x >= &modulus {
            to_limbs(&(x % &modulus), n)
        } else {
            to_limbs(x, n)
        };
        let bits = e.bits();
        // Window width by exponent size, as in GMP's table.
        let w: u64 = match bits {
            0..=7 => 1,
            8..=24 => 2,
            25..=80 => 3,
            81..=240 => 4,
            241..=672 => 5,
            _ => 6,
        };
        // Odd powers x, x^3, ..., x^(2^w - 1) in Montgomery form.
        let mut base = vec![0u64; n];
        self.mul(&mut base, &xr, &self.rr, &mut t);
        let count = 1usize << (w - 1);
        let mut table = vec![0u64; n * count];
        table[..n].copy_from_slice(&base);
        if count > 1 {
            let mut x2 = vec![0u64; n];
            self.sqr(&mut x2, &base, &mut t);
            for i in 1..count {
                let (prev, cur) = table.split_at_mut(i * n);
                self.mul(&mut cur[..n], &prev[(i - 1) * n..], &x2, &mut t);
            }
        }
        let mut acc = vec![0u64; n];
        let mut tmp = vec![0u64; n];
        let mut started = false;
        let mut i = bits as i64 - 1;
        while i >= 0 {
            if !e.bit(i as u64) {
                if started {
                    self.sqr(&mut tmp, &acc, &mut t);
                    std::mem::swap(&mut acc, &mut tmp);
                }
                i -= 1;
                continue;
            }
            // The longest window ending in a set bit, at most w wide.
            let lo_min = (i - w as i64 + 1).max(0);
            let mut lo = lo_min;
            while !e.bit(lo as u64) {
                lo += 1;
            }
            let mut val = 0usize;
            for j in (lo..=i).rev() {
                val = (val << 1) | e.bit(j as u64) as usize;
            }
            let entry = &table[(val >> 1) * n..(val >> 1) * n + n];
            if started {
                for _ in lo..=i {
                    self.sqr(&mut tmp, &acc, &mut t);
                    std::mem::swap(&mut acc, &mut tmp);
                }
                self.mul(&mut tmp, &acc, entry, &mut t);
                std::mem::swap(&mut acc, &mut tmp);
            } else {
                acc.copy_from_slice(entry);
                started = true;
            }
            i = lo - 1;
        }
        // Out of Montgomery form: acc * 1 * R^-1.
        let mut one = vec![0u64; n];
        one[0] = 1;
        self.mul(&mut tmp, &acc, &one, &mut t);
        from_limbs(&tmp)
    }
}

/// `t[..2 n] = a b` for `n`-word `a`, `b` (schoolbook); `t` has `2 n + 1`
/// words.
pub(super) fn mul_full(t: &mut [u64], a: &[u64], b: &[u64], n: usize) {
    t[..2 * n + 1].fill(0);
    for (i, &bi) in b[..n].iter().enumerate() {
        t[i + n] = add_mul(&mut t[i..i + n], &a[..n], bi);
    }
}

/// `t[..2 n] = a^2` for an `n`-word `a`; `t` has `2 n + 1` words.
pub(super) fn sqr_full(t: &mut [u64], a: &[u64], n: usize) {
    t[..2 * n + 1].fill(0);
    // Off-diagonal products once ...
    for i in 0..n {
        t[i + n] = add_mul(&mut t[2 * i + 1..i + n], &a[i + 1..n], a[i]);
    }
    // ... doubled, plus the squares on the diagonal.
    let mut top = 0u64;
    for w in t[..2 * n].iter_mut() {
        let nw = (*w << 1) | top;
        top = *w >> 63;
        *w = nw;
    }
    let mut c = 0u64;
    for i in 0..n {
        let sq = a[i] as u128 * a[i] as u128;
        let s = t[2 * i] as u128 + (sq as u64) as u128 + c as u128;
        t[2 * i] = s as u64;
        let s2 = t[2 * i + 1] as u128 + ((sq >> 64) as u64) as u128 + (s >> 64);
        t[2 * i + 1] = s2 as u64;
        c = (s2 >> 64) as u64;
    }
}

/// `t += a * y` over `a.len()` words; the carry out.
#[inline(always)]
pub(super) fn add_mul(t: &mut [u64], a: &[u64], y: u64) -> u64 {
    let mut c = 0u64;
    for (tj, &aj) in t.iter_mut().zip(a) {
        let s = *tj as u128 + aj as u128 * y as u128 + c as u128;
        *tj = s as u64;
        c = (s >> 64) as u64;
    }
    c
}

pub(super) fn less(a: &[u64], b: &[u64]) -> bool {
    for (x, y) in a.iter().rev().zip(b.iter().rev()) {
        if x != y {
            return x < y;
        }
    }
    false
}

pub(super) fn to_limbs(x: &BigUint, n: usize) -> Vec<u64> {
    let mut v: Vec<u64> = x.iter_u64_digits().collect();
    v.resize(n, 0);
    v
}

pub(super) fn from_limbs(v: &[u64]) -> BigUint {
    let mut digits = Vec::with_capacity(v.len() * 2);
    for &w in v {
        digits.push(w as u32);
        digits.push((w >> 32) as u32);
    }
    BigUint::new(digits)
}

#[cfg(test)]
#[path = "montgomery/tests.rs"]
mod tests;
