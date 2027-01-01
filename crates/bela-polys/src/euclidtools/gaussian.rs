//! Cheap exact coprimality certificates for Gaussian-rational polynomials.
//!
//! Substitute mixed-radix powers of t (Kronecker substitution), then reduce
//! modulo a Gaussian prime. A degree-preserving image with gcd 1 proves
//! coprimality. Where there are too many monomials for that, all generators but
//! one are replaced by numbers. Every inconclusive image falls back to the
//! ordinary PRS.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

use super::Gcd;
use crate::densearith::dmp_quo;
use crate::densebasic::{Dmp, dmp_convert, dmp_degree_list, dmp_to_dict};
use crate::densetools::{dmp_clear_denoms, dmp_ground_monic};
use crate::domain::{Coef, Dom, PResult};
use crate::galoistools::{gf_gcd, invert};

pub(super) fn coprime(f: &Dmp, g: &Dmp, u: usize) -> bool {
    let degrees_f = dmp_degree_list(f, u);
    let degrees_g = dmp_degree_list(g, u);
    if degrees_f.iter().any(|d| *d < 0) || degrees_g.iter().any(|d| *d < 0) {
        return false;
    }
    by_monomials(f, g, u, &degrees_f, &degrees_g)
        || (u > 0 && by_values(f, g, u, &degrees_f, &degrees_g))
}

/// `c` modulo `p`, where `i` is a square root of -1. None if a denominator
/// vanishes.
fn residue(c: &Coef, p: u64, i: u64) -> Option<u64> {
    let Coef::GRat(z) = c else { return None };
    let modulo = |n: &BigInt| n.mod_floor(&BigInt::from(p)).to_u64().unwrap();
    let component = |q: &num_rational::BigRational| -> Option<u64> {
        let d = modulo(q.denom());
        if d.is_zero() {
            return None;
        }
        Some(modulo(q.numer()) * invert(d, p).ok()? % p)
    };
    Some((component(&z.0)? + i * component(&z.1)?) % p)
}

/// How often other values are tried for one generator.
const TRIES: u64 = 3;

/// A common divisor that contains a generator still does, and still divides
/// both, when the others get values where the leading coefficients don't vanish.
/// So the two are coprime if the images are, for each generator in turn.
fn by_values(f: &Dmp, g: &Dmp, u: usize, degrees_f: &[i64], degrees_g: &[i64]) -> bool {
    // 256**2 == -1 (mod 65537).
    let (p, i) = (65_537, 256);
    let terms = |f: &Dmp| -> Option<Vec<(Vec<usize>, u64)>> {
        dmp_to_dict(f, u)
            .into_iter()
            .map(|(m, c)| Some((m.to_vec(), residue(&c, p, i)?)))
            .collect()
    };
    let (Some(f), Some(g)) = (terms(f), terms(g)) else {
        return false;
    };
    let power = |base: u64, exponent: usize| {
        let (mut result, mut base, mut exponent) = (1, base, exponent);
        while exponent > 0 {
            if exponent % 2 == 1 {
                result = result * base % p;
            }
            base = base * base % p;
            exponent /= 2;
        }
        result
    };
    (0..=u).all(|own| {
        if degrees_f[own] == 0 || degrees_g[own] == 0 {
            return true;
        }
        let image = |terms: &[(Vec<usize>, u64)], degree: i64, attempt: u64| {
            let degree = degree as usize;
            let mut out = vec![0; degree + 1];
            for (monomial, c) in terms {
                let mut value = *c;
                for (k, &e) in monomial.iter().enumerate() {
                    if k != own && e > 0 {
                        let at = 2 + (7_919 * (k as u64 + 1) + 104_729 * attempt) % (p - 2);
                        value = value * power(at, e) % p;
                    }
                }
                let slot = &mut out[degree - monomial[own]];
                *slot = (*slot + value) % p;
            }
            (out[0] != 0).then_some(out)
        };
        (0..TRIES).any(|attempt| {
            let a = image(&f, degrees_f[own], attempt);
            let b = image(&g, degrees_g[own], attempt);
            matches!((a, b), (Some(a), Some(b)) if gf_gcd(&a, &b, p).is_ok_and(|h| h.len() == 1))
        })
    })
}

fn by_monomials(f: &Dmp, g: &Dmp, u: usize, degrees_f: &[i64], degrees_g: &[i64]) -> bool {
    let mut weights = vec![];
    let mut size = 1usize;
    for (a, b) in degrees_f.iter().zip(degrees_g) {
        weights.push(size);
        let Some(next) = size.checked_mul((*a).max(*b) as usize + 1) else {
            return false;
        };
        if next > 256 {
            return false;
        }
        size = next;
    }
    let encode = |f: &Dmp| -> Vec<(usize, Coef)> {
        dmp_to_dict(f, u)
            .into_iter()
            .map(|(m, c)| (m.iter().zip(&weights).map(|(e, w)| e * w).sum(), c))
            .collect()
    };
    let (f, g) = (encode(f), encode(g));
    // I -> i with i^2 == -1 (mod p). All coefficient denominators and
    // both weighted leading coefficients must survive the reduction.
    for (p, i) in [(5, 2), (13, 5), (17, 4)] {
        let image = |terms: &[(usize, Coef)]| -> Option<Vec<u64>> {
            let degree = terms.iter().map(|(e, _)| *e).max()?;
            let mut out = vec![0; degree + 1];
            for (e, c) in terms {
                out[degree - e] = residue(c, p, i)?;
            }
            (out[0] != 0).then_some(out)
        };
        if let (Some(a), Some(b)) = (image(&f), image(&g)) {
            if gf_gcd(&a, &b, p).is_ok_and(|h| h.len() == 1) {
                return true;
            }
        }
    }
    false
}

/// The monic gcd over `QQ_I[X]` and its cofactors, computed fraction-free:
/// clear denominators once, take the primitive PRS gcd over `ZZ_I[X]`, and
/// make it monic over `QQ_I`. A gcd over a field is unique up to a unit, so
/// this is the same polynomial as the subresultant PRS over `QQ_I`, without
/// a rational normalization after every coefficient operation.
pub(super) fn qq_i_prs_gcd(f: &Dmp, g: &Dmp, u: usize) -> PResult<Gcd<Dmp>> {
    let (qq_i, zz_i) = (Dom::QQ_I, Dom::ZZ_I);
    let (_, fz) = dmp_clear_denoms(f, u, &qq_i, Some(&zz_i), true);
    let (_, gz) = dmp_clear_denoms(g, u, &qq_i, Some(&zz_i), true);
    let h = if u == 0 {
        Dmp::L(super::dup_rr_prs_gcd(fz.leaf(), gz.leaf(), &zz_i)?.0)
    } else {
        super::dmp_rr_prs_gcd(&fz, &gz, u, &zz_i)?.0
    };
    let h = dmp_ground_monic(&dmp_convert(&h, u, &zz_i, &qq_i), u, &qq_i)?;
    let (cff, cfg) = (dmp_quo(f, &h, u, &qq_i)?, dmp_quo(g, &h, u, &qq_i)?);
    Ok((h, cff, cfg))
}

#[cfg(test)]
mod tests;
