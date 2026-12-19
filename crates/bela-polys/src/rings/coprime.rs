//! A cheap certificate that two polynomials over the integers or Gaussian
//! integers have no common factor of positive degree.
//!
//! For each generator `x` in which both polynomials have positive degree,
//! the other generators are replaced by fixed residues modulo a prime. When
//! neither leading coefficient in `x` vanishes there, the image of any
//! common factor divides both images with its degree in `x` intact, so a
//! constant image gcd proves that every common factor is free of `x`. A
//! common factor of positive degree involves some generator that occurs in
//! both polynomials, so passing every such generator proves the gcd lies
//! in the ground domain. An inconclusive image never supplies a proof.

use num_bigint::BigInt;
use num_traits::ToPrimitive as _;

use super::SPoly;
use crate::domain::{Coef, Dom};
use crate::galoistools::gf_gcd;
use crate::zmod;

/// Fixed pseudo-random residues, one per generator, for attempt `seed`.
fn point(n: usize, seed: u64, prime: u64) -> Vec<u64> {
    let mut s = 0x9E37_79B9_7F4A_7C15u64 ^ seed.wrapping_mul(0xD1B5_4A32_D192_ED03);
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            2 + s % (prime - 3)
        })
        .collect()
}

fn residue(n: &BigInt, prime: u64) -> u64 {
    let r = (n % prime as i64).to_i64().expect("remainder fits");
    r.rem_euclid(prime as i64) as u64
}

/// The univariate image in generator `var` (highest degree first), or
/// `None` when its leading coefficient vanishes.
fn image(f: &SPoly, var: usize, at: &[u64], degree: usize, prime: u64, i: u64) -> Option<Vec<u64>> {
    let mut out = vec![0u64; degree + 1];
    for (m, c) in f.terms.iter() {
        let mut v = match c {
            Coef::Int(n) => residue(n, prime),
            Coef::GInt(n) => zmod::add(
                residue(&n.0, prime),
                zmod::mul(i, residue(&n.1, prime), prime),
                prime,
            ),
            _ => return None,
        };
        for (i, (&e, &a)) in m.iter().zip(at).enumerate() {
            if i != var && e > 0 && v != 0 {
                v = zmod::mul(v, zmod::pow(a, e as u64, prime), prime);
            }
        }
        let slot = degree - m[var];
        out[slot] = zmod::add(out[slot], v, prime);
    }
    (out[0] != 0).then_some(out)
}

/// Whether `f` and `g` over `ZZ` or `ZZ_I` provably share no factor of
/// positive degree (their gcd is then the gcd of their ground contents).
/// For Gaussian integers choose a split prime and reduce I to a square
/// root of -1 in its residue field.
pub(crate) fn coprime(f: &SPoly, g: &SPoly) -> bool {
    let (prime, i) = match f.ring.dom {
        Dom::ZZ => (2_147_483_647, 0),
        Dom::ZZ_I => (1_000_000_009, 569_522_298),
        _ => return false,
    };
    if f.ring != g.ring || f.is_ground() || g.is_ground() {
        return false;
    }
    let n = f.ring.ngens();
    'vars: for var in 0..n {
        let (df, dg) = (f.degree(var), g.degree(var));
        if df <= 0 || dg <= 0 {
            continue;
        }
        if df.max(dg) > 256 && f.ring.dom == Dom::ZZ_I {
            return false;
        }
        for seed in 0..3 {
            let at = point(n, var as u64 * 3 + seed, prime);
            // Use the conjugate residue map on the second attempt. A
            // leading coefficient may vanish at one split prime ideal
            // regardless of the point, but not at the conjugate ideal.
            let i = if i != 0 && seed == 1 { prime - i } else { i };
            let (Some(a), Some(b)) = (
                image(f, var, &at, df as usize, prime, i),
                image(g, var, &at, dg as usize, prime, i),
            ) else {
                continue;
            };
            match gf_gcd(&a, &b, prime) {
                Ok(h) if h.len() == 1 => continue 'vars,
                Ok(_) if i == 0 => return false,
                _ => continue,
            }
        }
        return false;
    }
    true
}

#[cfg(test)]
#[path = "coprime_tests.rs"]
mod tests;

#[cfg(test)]
mod cancel_tests;
