//! Residues modulo a fixed odd modulus of two or more words, for the long
//! chains of products in the probable-prime tests (Miller-Rabin and the
//! Lucas tests of `isprime`).
//!
//! A residue is a slice of `n` words in one of two representations:
//! Montgomery form `x R mod m` for any odd modulus, or plain residues for a
//! pseudo-Mersenne modulus `m = 2^p - c` with a small `c`, which reduces a
//! product by folding its high part (`2^p = c mod m`) in linear time instead
//! of a Montgomery reduction's quadratic one. Both representations are
//! linear (the representation of `a + b` or `k a` is the sum or `k` times
//! the representations), so addition, subtraction and products with small
//! integers are shared.

use num_bigint::BigUint;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use super::montgomery::{Odd, add_mul, from_limbs, less, mul_full, sqr_full, to_limbs};

/// The largest `c` taken as pseudo-Mersenne, `m = 2^p - c`.
const PSEUDO_MERSENNE_C: u64 = 1 << 32;

/// `m = 2^p - c`, `c < 2^32`, `p > 64`.
struct PseudoMersenne {
    m: Vec<u64>,
    p: u64,
    c: u64,
}

enum Kind {
    Montgomery(Odd),
    PseudoMersenne(PseudoMersenne),
}

/// The ring of residues modulo an odd `m` of more than one word.
pub(crate) struct ModRing {
    kind: Kind,
    /// The top 64 bits of `m` and the shift that takes them down.
    top: u64,
    top_shift: u64,
    /// The representation of 1.
    one: Vec<u64>,
    /// Scratch for products: `3 n + 4` words.
    t: Vec<u64>,
}

impl ModRing {
    /// The ring for odd `m >= 2^64`.
    pub(crate) fn new(m: &BigUint) -> ModRing {
        debug_assert!(m.bits() > 64 && m.bit(0));
        let bits = m.bits();
        let c = (BigUint::one() << bits) - m;
        let kind = match c.to_u64() {
            Some(c) if c < PSEUDO_MERSENNE_C => Kind::PseudoMersenne(PseudoMersenne {
                m: m.iter_u64_digits().collect(),
                p: bits,
                c,
            }),
            _ => Kind::Montgomery(Odd::new(m)),
        };
        let n = m.iter_u64_digits().len();
        let top_shift = bits - 64;
        let top = (m >> top_shift).to_u64().expect("64 bits");
        let mut ring = ModRing {
            kind,
            top,
            top_shift,
            one: vec![],
            t: vec![0; 3 * n + 4],
        };
        ring.one = ring.encode_residue(&BigUint::one());
        ring
    }

    pub(crate) fn n(&self) -> usize {
        self.modulus().len()
    }

    fn modulus(&self) -> &[u64] {
        match &self.kind {
            Kind::Montgomery(o) => &o.m,
            Kind::PseudoMersenne(pm) => &pm.m,
        }
    }

    /// The representation of 1.
    pub(crate) fn one(&self) -> Vec<u64> {
        self.one.clone()
    }

    /// The representation of `x mod m`.
    pub(crate) fn encode_residue(&mut self, x: &BigUint) -> Vec<u64> {
        let n = self.n();
        let modulus = from_limbs(self.modulus());
        let x = if x >= &modulus {
            x % &modulus
        } else {
            x.clone()
        };
        let x = to_limbs(&x, n);
        match &self.kind {
            Kind::Montgomery(o) => {
                let mut out = vec![0; n];
                o.mul(&mut out, &x, &o.rr, &mut self.t);
                out
            }
            Kind::PseudoMersenne(_) => x,
        }
    }

    /// The residue `a` represents, in `[0, m)`.
    #[cfg(test)]
    pub(crate) fn decode_residue(&mut self, a: &[u64]) -> BigUint {
        match &self.kind {
            Kind::Montgomery(o) => {
                let n = o.n();
                let mut one = vec![0; n];
                one[0] = 1;
                let mut out = vec![0; n];
                o.mul(&mut out, a, &one, &mut self.t);
                from_limbs(&out)
            }
            Kind::PseudoMersenne(_) => from_limbs(a),
        }
    }

    /// `out = a b`.
    pub(crate) fn mul(&mut self, out: &mut [u64], a: &[u64], b: &[u64]) {
        match &self.kind {
            Kind::Montgomery(o) => o.mul(out, a, b, &mut self.t),
            Kind::PseudoMersenne(pm) => {
                mul_full(&mut self.t, a, b, pm.m.len());
                pm.reduce(out, &mut self.t);
            }
        }
    }

    /// `out = a^2`.
    pub(crate) fn sqr(&mut self, out: &mut [u64], a: &[u64]) {
        match &self.kind {
            Kind::Montgomery(o) => o.sqr(out, a, &mut self.t),
            Kind::PseudoMersenne(pm) => {
                sqr_full(&mut self.t, a, pm.m.len());
                pm.reduce(out, &mut self.t);
            }
        }
    }

    /// `a = a^2`.
    pub(crate) fn sqr_in_place(&mut self, a: &mut [u64], tmp: &mut [u64]) {
        self.sqr(tmp, a);
        a.copy_from_slice(tmp);
    }

    /// `a = (a + b) mod m`.
    pub(crate) fn add_assign(&self, a: &mut [u64], b: &[u64]) {
        let m = self.modulus();
        let mut carry = false;
        for (x, &y) in a.iter_mut().zip(b) {
            let (s1, o1) = x.overflowing_add(y);
            let (s2, o2) = s1.overflowing_add(carry as u64);
            *x = s2;
            carry = o1 | o2;
        }
        if carry || !less(a, m) {
            sub_in_place(a, m);
        }
    }

    /// `a = (a - b) mod m`.
    pub(crate) fn sub_assign(&self, a: &mut [u64], b: &[u64]) {
        if sub_in_place(a, b) {
            add_in_place(a, self.modulus());
        }
    }

    /// `a = -a mod m`.
    pub(crate) fn neg_assign(&self, a: &mut [u64]) {
        if a.iter().any(|&w| w != 0) {
            let m = self.modulus().to_vec();
            let mut r = m;
            sub_in_place(&mut r, a);
            a.copy_from_slice(&r);
        }
    }

    /// `a = k a mod m` for a word `k`.
    pub(crate) fn mul_word_assign(&self, a: &mut [u64], k: u64) {
        let n = a.len();
        let mut wide = vec![0u64; n + 1];
        wide[n] = add_mul(&mut wide[..n], a, k);
        self.reduce_wide(&mut wide);
        a.copy_from_slice(&wide[..n]);
    }

    /// `a = k a mod m` for a signed word `k`.
    pub(crate) fn mul_signed_assign(&self, a: &mut [u64], k: i64) {
        self.mul_word_assign(a, k.unsigned_abs());
        if k < 0 {
            self.neg_assign(a);
        }
    }

    /// Reduce an `n + 1`-word `x < 2^64 m` modulo `m` in place.
    fn reduce_wide(&self, x: &mut [u64]) {
        let m = self.modulus();
        let n = m.len();
        // q = floor(x_top / (m_top + 1)) is at most floor(x / m) and short
        // of it by at most 2.
        let xt = shr_u128(x, self.top_shift);
        let q = xt / (self.top as u128 + 1);
        if q != 0 {
            let q = q as u64;
            let mut borrow = 0u64;
            for j in 0..n {
                let prod = m[j] as u128 * q as u128 + borrow as u128;
                let (d, o) = x[j].overflowing_sub(prod as u64);
                x[j] = d;
                borrow = (prod >> 64) as u64 + o as u64;
            }
            x[n] = x[n].wrapping_sub(borrow);
        }
        while x[n] != 0 || !less(&x[..n], m) {
            let b = sub_in_place(&mut x[..n], m);
            x[n] = x[n].wrapping_sub(b as u64);
        }
    }

    /// `base^e` for a word `base < m` and `e >= 1`, as a representation:
    /// square and multiply by the word (linear time) for each set bit.
    pub(crate) fn pow_word(&mut self, base: u64, e: &BigUint) -> Vec<u64> {
        debug_assert!(!e.is_zero());
        let n = self.n();
        let mut acc = self.one();
        self.mul_word_assign(&mut acc, base);
        let mut tmp = vec![0u64; n];
        for i in (0..e.bits() - 1).rev() {
            self.sqr_in_place(&mut acc, &mut tmp);
            if e.bit(i) {
                self.mul_word_assign(&mut acc, base);
            }
        }
        acc
    }
}

impl PseudoMersenne {
    /// `out = t mod m` for a `2 n`-word `t` (`t` has `3 n + 4` words: the
    /// product, two spare words and room for the high part; clobbered).
    fn reduce(&self, out: &mut [u64], t: &mut [u64]) {
        let n = self.m.len();
        let (limb, bit) = ((self.p / 64) as usize, (self.p % 64) as u32);
        let (t, hi_buf) = t.split_at_mut(2 * n + 2);
        let mut len = 2 * n;
        t[len] = 0;
        t[len + 1] = 0;
        // Fold the part above 2^p down: hi 2^p + lo = hi c + lo (mod m).
        loop {
            while len > 0 && t[len - 1] == 0 {
                len -= 1;
            }
            let above = len > limb + 1 || (len == limb + 1 && (bit == 0 || t[limb] >> bit != 0));
            if !above {
                break;
            }
            // hi = t >> p, at most len - limb words.
            let hl = len - limb;
            let hi = &mut hi_buf[..hl];
            for j in 0..hl {
                let lo_part = t[limb + j] >> bit;
                let hi_part = if bit == 0 || limb + j + 1 >= len {
                    0
                } else {
                    t[limb + j + 1] << (64 - bit)
                };
                hi[j] = lo_part | hi_part;
            }
            if bit == 0 {
                t[limb..len].fill(0);
            } else {
                t[limb] &= (1u64 << bit) - 1;
                t[limb + 1..len].fill(0);
            }
            // t += hi * c.
            let carry = add_mul(&mut t[..hl], hi, self.c);
            let mut k = hl;
            let mut c = carry;
            while c != 0 {
                let (s, o) = t[k].overflowing_add(c);
                t[k] = s;
                c = o as u64;
                k += 1;
            }
            len = len.max(k);
        }
        // Now t < 2^p; m = 2^p - c, so at most a few subtractions remain.
        while !less(&t[..n], &self.m) || t[n..len.max(n)].iter().any(|&w| w != 0) {
            sub_in_place(&mut t[..n], &self.m);
        }
        out[..n].copy_from_slice(&t[..n]);
    }
}

/// `a -= b` over `a.len()` words; whether it borrowed.
fn sub_in_place(a: &mut [u64], b: &[u64]) -> bool {
    let mut borrow = false;
    for (x, &y) in a.iter_mut().zip(b) {
        let (d1, o1) = x.overflowing_sub(y);
        let (d2, o2) = d1.overflowing_sub(borrow as u64);
        *x = d2;
        borrow = o1 | o2;
    }
    borrow
}

/// `a += b` over `a.len()` words, dropping the carry.
fn add_in_place(a: &mut [u64], b: &[u64]) {
    let mut carry = false;
    for (x, &y) in a.iter_mut().zip(b) {
        let (s1, o1) = x.overflowing_add(y);
        let (s2, o2) = s1.overflowing_add(carry as u64);
        *x = s2;
        carry = o1 | o2;
    }
}

/// The low 128 bits of `x >> s`.
fn shr_u128(x: &[u64], s: u64) -> u128 {
    let (limb, bit) = ((s / 64) as usize, (s % 64) as u32);
    let word = |i: usize| x.get(i).copied().unwrap_or(0) as u128;
    let lo = word(limb) | (word(limb + 1) << 64);
    let next = word(limb + 2);
    if bit == 0 {
        lo
    } else {
        (lo >> bit) | (next << (128 - bit))
    }
}

#[cfg(test)]
#[path = "modring/tests.rs"]
mod tests;
