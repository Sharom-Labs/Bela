//! Multiplication of large integers by number-theoretic transforms modulo
//! three primes below `2^62`, recombined by the Chinese remainder theorem.
//!
//! Each operand's 64-bit words are the coefficients of a polynomial; the
//! product's coefficients are below `len * 2^128 < P0 P1 P2 ~ 2^182`, so
//! the three residues determine them exactly. The forward transform is
//! decimation in frequency (natural order in, bit-reversed out) and the
//! inverse decimation in time (bit-reversed in, natural out), so no
//! permutation is ever done. Butterflies multiply by twiddles with Shoup's
//! precomputed quotients and keep values lazily in `[0, 2p)` (Harvey's
//! butterflies); the pointwise products are Montgomery's.

pub(super) mod matrix;

use std::cell::RefCell;
use std::rc::Rc;

/// `(p, a generator of the multiplicative group)`, `p = c 2^k + 1` with
/// `k >= 55`.
const PRIMES: [(u64, u64); 3] = [
    (2485986994308513793, 5), // 69 * 2^55 + 1
    (1945555039024054273, 5), // 27 * 2^56 + 1
    (2053641430080946177, 7), // 57 * 2^55 + 1
];

/// The largest transform length the primes support.
pub(super) const MAX_LOG_LEN: u32 = 55;

/// Twiddle tables are kept for lengths up to `2^CACHE_LOG_LEN`.
const CACHE_LOG_LEN: u32 = 16;

#[derive(Clone, Copy)]
struct Prime {
    p: u64,
    g: u64,
    /// `-p^-1 mod 2^64`.
    pinv: u64,
    /// `R^2 mod p`, `R = 2^64`.
    r2: u64,
    /// `floor(2^128 / p)` in two words.
    recip_hi: u64,
    recip_lo: u64,
}

impl Prime {
    fn new((p, g): (u64, u64)) -> Prime {
        let mut inv = 1u64;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(p.wrapping_mul(inv)));
        }
        let r = ((1u128 << 64) % p as u128) as u64;
        let r2 = ((r as u128 * r as u128) % p as u128) as u64;
        // floor(2^128 / p) = floor((2^128 - 1) / p) for p not a power of 2.
        let recip = u128::MAX / p as u128;
        Prime {
            p,
            g,
            pinv: inv.wrapping_neg(),
            r2,
            recip_hi: (recip >> 64) as u64,
            recip_lo: recip as u64,
        }
    }

    /// `a b R^-1 mod p` in `[0, 2p)`, for `a b < p 2^64`.
    #[inline(always)]
    fn mont_lazy(self, a: u64, b: u64) -> u64 {
        let t = a as u128 * b as u128;
        let m = (t as u64).wrapping_mul(self.pinv);
        ((t + m as u128 * self.p as u128) >> 64) as u64
    }

    #[inline(always)]
    fn mont(self, a: u64, b: u64) -> u64 {
        let u = self.mont_lazy(a, b);
        if u >= self.p { u - self.p } else { u }
    }

    /// `x R mod p`.
    fn to_mont(self, x: u64) -> u64 {
        self.mont(x % self.p, self.r2)
    }

    /// `base^e mod p`, plain in and out.
    fn pow(self, base: u64, mut e: u64) -> u64 {
        let mut b = self.to_mont(base);
        let mut r = self.to_mont(1);
        while e > 0 {
            if e & 1 == 1 {
                r = self.mont(r, b);
            }
            b = self.mont(b, b);
            e >>= 1;
        }
        self.mont(r, 1)
    }

    fn mul(self, a: u64, b: u64) -> u64 {
        self.mont(self.mont(a, b), self.r2)
    }

    /// `w` with its Shoup quotient `floor(w 2^64 / p)`, for `w < p`.
    #[inline]
    fn shoup(self, w: u64) -> (u64, u64) {
        // floor(w 2^64 / p) from the reciprocal floor(2^128 / p), short
        // by at most 2, then corrected.
        let mut q = (w as u128 * self.recip_hi as u128
            + ((w as u128 * self.recip_lo as u128) >> 64)) as u64;
        let mut r = ((w as u128) << 64).wrapping_sub(q as u128 * self.p as u128);
        while r >= self.p as u128 {
            r -= self.p as u128;
            q += 1;
        }
        (w, q)
    }
}

/// `a w mod p` in `[0, 2p)` for any word `a`, with `wq = floor(w 2^64 / p)`.
#[inline(always)]
fn mul_shoup(a: u64, w: u64, wq: u64, p: u64) -> u64 {
    let q = ((a as u128 * wq as u128) >> 64) as u64;
    a.wrapping_mul(w).wrapping_sub(q.wrapping_mul(p))
}

/// Twiddles for a transform of length `2^k`: entries `[h, 2h)` hold
/// `w_{2h}^j` for `j < h` (forward) or their inverses, with quotients.
struct Tables {
    fwd: Vec<(u64, u64)>,
    inv: Vec<(u64, u64)>,
}

fn tables(pr: Prime, k: u32) -> Tables {
    let len = 1usize << k;
    let w = pr.pow(pr.g, (pr.p - 1) >> k); // a primitive 2^k-th root of 1
    let build = |w: u64| {
        let mut t = vec![(0u64, 0u64); len.max(2)];
        let mut h = len / 2;
        let mut wh = w;
        while h >= 1 {
            let (whv, whq) = pr.shoup(wh);
            let mut x = 1u64;
            for j in 0..h {
                t[h + j] = pr.shoup(x);
                let y = mul_shoup(x, whv, whq, pr.p);
                x = if y >= pr.p { y - pr.p } else { y };
            }
            wh = pr.mul(wh, wh);
            h /= 2;
        }
        t
    };
    Tables {
        fwd: build(w),
        inv: build(pr.pow(w, pr.p - 2)),
    }
}

thread_local! {
    static CACHE: RefCell<Vec<Vec<Option<Rc<Tables>>>>> =
        RefCell::new(vec![vec![]; PRIMES.len()]);
}

fn cached_tables(i: usize, pr: Prime, k: u32) -> Rc<Tables> {
    if k > CACHE_LOG_LEN {
        return Rc::new(tables(pr, k));
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let v = &mut c[i];
        if v.len() <= k as usize {
            v.resize(k as usize + 1, None);
        }
        v[k as usize]
            .get_or_insert_with(|| Rc::new(tables(pr, k)))
            .clone()
    })
}

/// Forward transform; values in `[0, 2p)` stay there.
fn forward(p: u64, a: &mut [u64], tw: &[(u64, u64)]) {
    let len = a.len();
    let p2 = 2 * p;
    let mut h = len / 2;
    while h >= 1 {
        let w = &tw[h..2 * h];
        for block in a.chunks_exact_mut(2 * h) {
            let (lo, hi) = block.split_at_mut(h);
            for ((x, y), &(wj, wq)) in lo.iter_mut().zip(hi.iter_mut()).zip(w) {
                let (u, v) = (*x, *y);
                let s = u + v;
                *x = if s >= p2 { s - p2 } else { s };
                *y = mul_shoup(u + p2 - v, wj, wq, p);
            }
        }
        h /= 2;
    }
}

/// Inverse transform (without the `1/len`); values in `[0, 2p)` stay there.
fn inverse(p: u64, a: &mut [u64], tw: &[(u64, u64)]) {
    let len = a.len();
    let p2 = 2 * p;
    let mut h = 1;
    while h < len {
        let w = &tw[h..2 * h];
        for block in a.chunks_exact_mut(2 * h) {
            let (lo, hi) = block.split_at_mut(h);
            for ((x, y), &(wj, wq)) in lo.iter_mut().zip(hi.iter_mut()).zip(w) {
                let u = *x;
                let v = mul_shoup(*y, wj, wq, p);
                let s = u + v;
                *x = if s >= p2 { s - p2 } else { s };
                let d = u + p2 - v;
                *y = if d >= p2 { d - p2 } else { d };
            }
        }
        h *= 2;
    }
}

/// The cyclic convolution of `a` and `b` (`None` for a square) modulo the
/// prime, for `a.len() + b.len() <= 2^k`, reduced to `[0, p)`.
fn convolve(i: usize, pr: Prime, k: u32, a: &[u64], b: Option<&[u64]>) -> Vec<u64> {
    let len = 1usize << k;
    let p = pr.p;
    let load = |x: &[u64]| {
        let mut v = vec![0u64; len];
        for (d, &s) in v.iter_mut().zip(x) {
            *d = s % p;
        }
        v
    };
    let tw = cached_tables(i, pr, k);
    let mut fa = load(a);
    forward(p, &mut fa, &tw.fwd);
    match b {
        Some(b) => {
            let mut fb = load(b);
            forward(p, &mut fb, &tw.fwd);
            for (x, &y) in fa.iter_mut().zip(&fb) {
                *x = pr.mont_lazy(*x, y);
            }
        }
        None => {
            for x in fa.iter_mut() {
                *x = pr.mont_lazy(*x, *x);
            }
        }
    }
    inverse(p, &mut fa, &tw.inv);
    // The pointwise products carry R^-1: scale by len^-1 R.
    let r = ((1u128 << 64) % p as u128) as u64;
    let scale = pr.mul(pr.pow(len as u64 % p, p - 2), r);
    let (s, sq) = pr.shoup(scale);
    for x in fa.iter_mut() {
        let y = mul_shoup(*x, s, sq, p);
        *x = if y >= p { y - p } else { y };
    }
    fa
}

/// The words of `a b` (`b = None` squares), `a.len() + b.len()` of them.
pub(super) fn mul(a: &[u64], b: Option<&[u64]>) -> Vec<u64> {
    let n = a.len() + b.map_or(a.len(), <[u64]>::len);
    let k = n.next_power_of_two().trailing_zeros().max(1);
    assert!(k <= MAX_LOG_LEN, "operands too large for the transforms");
    let ps: Vec<Prime> = PRIMES.iter().map(|&q| Prime::new(q)).collect();
    let r: Vec<Vec<u64>> = ps
        .iter()
        .enumerate()
        .map(|(i, &pr)| convolve(i, pr, k, a, b))
        .collect();
    crt(&ps, &r, n)
}

/// Garner's recombination `x = v0 + p0 (v1 + p1 v2)` of the residues,
/// summed into words.
fn crt(ps: &[Prime], r: &[Vec<u64>], n: usize) -> Vec<u64> {
    let (m0, m1, m2) = (ps[0], ps[1], ps[2]);
    let (p0, p1, p2) = (m0.p, m1.p, m2.p);
    let inv01 = m1.shoup(m1.pow(p0 % p1, p1 - 2));
    let p0_2 = m2.shoup(p0 % p2);
    let inv012 = m2.shoup(m2.pow(m2.mul(p0 % p2, p1 % p2), p2 - 2));
    let red = |x: u64, p: u64| if x >= p { x - p } else { x };
    let p0p1 = p0 as u128 * p1 as u128;
    let mut out = vec![0u64; n + 3];
    for i in 0..n {
        let v0 = r[0][i];
        // v1 = (r1 - v0) / p0 mod p1
        let d1 = r[1][i] + 2 * p1 - red(v0 % p1, p1);
        let v1 = red(red(mul_shoup(d1, inv01.0, inv01.1, p1), 2 * p1), p1);
        // v2 = (r2 - v0 - p0 v1) / (p0 p1) mod p2
        let s = red(v0 % p2 + red(mul_shoup(v1, p0_2.0, p0_2.1, p2), p2), p2);
        let d2 = r[2][i] + p2 - s;
        let v2 = red(red(mul_shoup(d2, inv012.0, inv012.1, p2), p2), p2);
        // x = v0 + p0 v1 + p0 p1 v2 < 2^192
        let lo = v0 as u128 + p0 as u128 * v1 as u128;
        let t = (p0p1 as u64) as u128 * v2 as u128;
        let w0 = (lo as u64) as u128 + (t as u64) as u128;
        let mid = (lo >> 64) + (t >> 64) + (w0 >> 64) + (p0p1 >> 64) * v2 as u128;
        let words = [w0 as u64, mid as u64, (mid >> 64) as u64];
        let mut carry = 0u128;
        for (j, &w) in words.iter().enumerate() {
            let s = out[i + j] as u128 + w as u128 + carry;
            out[i + j] = s as u64;
            carry = s >> 64;
        }
        let mut j = i + 3;
        while carry != 0 {
            let s = out[j] as u128 + carry;
            out[j] = s as u64;
            carry = s >> 64;
            j += 1;
        }
    }
    out.truncate(n);
    out
}
