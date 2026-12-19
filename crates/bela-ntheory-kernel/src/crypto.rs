//! The integer kernels of SymPy's classical ciphers (`sympy.crypto`).
//!
//! Characters arrive as indices into the cipher alphabet; the Python layer
//! (`python/sympy_bela/crypto/`) maps strings to indices and back.

use crate::util::PowMod as _;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

/// Vigenère: `msg[i] + key[i % len(key)]` (or `-` for `decipher`) mod `n`.
/// `key` must be non-empty when `msg` is.
pub fn vigenere(msg: &[usize], key: &[usize], n: usize, decipher: bool) -> Vec<usize> {
    msg.iter()
        .zip(key.iter().cycle())
        .map(|(&m, &k)| {
            if decipher {
                (m + n - k % n) % n
            } else {
                (m + k) % n
            }
        })
        .collect()
}

/// Hill: each block of `k` symbols of `msg` (whose length is a multiple of
/// `k`) times the `k x k` row-major matrix `key`, mod `n`.
pub fn hill(key: &[BigInt], k: usize, msg: &[usize], n: usize) -> Vec<usize> {
    let n = BigInt::from(n);
    msg.chunks(k)
        .flat_map(|block| {
            let n = &n;
            (0..k).map(move |i| {
                let c: BigInt = (0..k).map(|j| &key[i * k + j] * block[j]).sum();
                c.mod_floor(n).to_usize().unwrap_or(0)
            })
        })
        .collect()
}

/// Bifid encryption on (row, column) positions: write the rows, then the
/// columns, and read the result off in pairs.
pub fn bifid_encipher(pos: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let rc: Vec<usize> = pos
        .iter()
        .map(|p| p.0)
        .chain(pos.iter().map(|p| p.1))
        .collect();
    rc.chunks(2).map(|p| (p[0], p[1])).collect()
}

/// Bifid decryption: the inverse of [`bifid_encipher`].
pub fn bifid_decipher(pos: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let rc: Vec<usize> = pos.iter().flat_map(|p| [p.0, p.1]).collect();
    let (r, c) = rc.split_at(pos.len());
    r.iter().zip(c).map(|(&a, &b)| (a, b)).collect()
}

/// The order in which the rail fence cipher reads `len` characters off
/// `rails` rails (a stable sort of the positions by rail), or `None` when
/// there are no rails to cycle through.
pub fn railfence_order(len: usize, rails: i64) -> Option<Vec<usize>> {
    if len == 0 {
        return Some(vec![]);
    }
    let r = usize::try_from(rails).ok().filter(|&r| r > 0)?;
    let cycle: Vec<usize> = (0..r).chain((1..r.saturating_sub(1)).rev()).collect();
    let mut idx: Vec<usize> = (0..len).collect();
    idx.sort_by_key(|&i| cycle[i % cycle.len()]);
    Some(idx)
}

/// The LFSR sequence over `Z/p` from the feedback coefficients `key` and
/// the initial state `fill` (`len(key) >= len(fill) > 0`): `n` terms.
pub fn lfsr_sequence(key: &[BigInt], fill: &[BigInt], n: usize, p: &BigInt) -> Vec<BigInt> {
    let mut s = fill.to_vec();
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let x: BigInt = key.iter().zip(&s).map(|(k, v)| (k * v).mod_floor(p)).sum();
        out.push(s.remove(0));
        s.push(x.mod_floor(p));
    }
    out
}

fn degree(c: &[BigInt]) -> Option<usize> {
    c.iter().rposition(|x| !x.is_zero()).filter(|&d| d > 0)
}

/// The connection polynomial of the sequence `s` over `Z/p` by SymPy's
/// Berlekamp-Massey iteration (coefficients are kept unreduced and only
/// taken mod `p` at the end, as SymPy does), lowest degree first. `None`
/// when SymPy's `Poly(C)` of a constant `C` fails.
pub fn lfsr_connection_polynomial(s: &[BigInt], p: &BigInt) -> Option<Vec<BigInt>> {
    let one = BigInt::from(1);
    let (mut c, mut b_poly) = (vec![one.clone()], vec![one.clone()]);
    let (mut m, mut b, mut l, mut n) = (1usize, one, 0usize, 0usize);
    while n < s.len() {
        let mut d = BigInt::zero();
        if l > 0 {
            let dc = degree(&c)?;
            let r = (l + 1).min(dc + 1);
            let sum: BigInt = (1..r).map(|i| &c[i] * &s[n - i]).sum();
            d = (&s[n] + sum).mod_floor(p);
        }
        if l == 0 {
            d = s[n].clone();
        }
        if d.is_zero() {
            m += 1;
            n += 1;
        } else if d > BigInt::zero() {
            let e = p - 2u32;
            let inv = if e < BigInt::zero() {
                BigInt::zero()
            } else {
                b.pow_mod(&e, p)
            };
            let q = &d * inv;
            let mut new_c = c.clone();
            new_c.resize(new_c.len().max(m + b_poly.len()), BigInt::zero());
            for (i, bi) in b_poly.iter().enumerate() {
                new_c[m + i] -= &q * bi;
            }
            if 2 * l > n {
                c = new_c;
                m += 1;
            } else {
                b_poly = std::mem::replace(&mut c, new_c);
                l = n + 1 - l;
                m = 1;
                b = d;
            }
            n += 1;
        }
    }
    let dc = degree(&c)?;
    Some(c[..=dc].iter().map(|x| x.mod_floor(p)).collect())
}
