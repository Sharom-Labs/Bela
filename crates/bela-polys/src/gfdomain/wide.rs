//! Univariate factorization for prime moduli wider than the word-size GF
//! kernels. All polynomial operations keep the domain's exact residues.

use num_bigint::{BigInt, BigUint};
use num_traits::{One, ToPrimitive};

use super::Factors;
use crate::densearith::{dup_exquo, dup_mul, dup_rem, dup_sub};
use crate::densebasic::{dup_degree, dup_lc, dup_strip};
use crate::densetools::{dup_diff, dup_monic};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::euclidtools::dup_gcd;
use crate::ff::FFDom;
use crate::galoistools::gf_random;

pub(super) fn factor(f: &[Coef], k: &Dom, field: &FFDom) -> PResult<(Coef, Factors)> {
    // The shared primality test is deterministic below this threshold
    // (the first strong pseudoprime to the first 13 prime bases). Don't
    // assume field identities on a probable prime outside that range.
    const PRIME_PROOF_LIMIT: u128 = 3_317_044_064_679_887_385_961_981;
    let f = dup_strip(f.to_vec());
    // A constant or linear polynomial has nothing to split.
    if dup_degree(&f) > 1 && field.p.to_u128().is_none_or(|n| n >= PRIME_PROOF_LIMIT) {
        return Err(PolyError::NotImplemented(format!(
            "GF({}) exceeds the certified wide factorization modulus range",
            field.p
        )));
    }
    if !field.is_field() {
        return Err(PolyError::Value(format!(
            "modulus {} is not prime",
            field.p
        )));
    }
    let p = field.p.to_biguint().expect("positive prime");
    let c = dup_lc(&f, k);
    if dup_degree(&f) <= 0 {
        return Ok((c, vec![]));
    }
    let f = dup_monic(&f, k)?;
    if dup_degree(&f) == 1 {
        return Ok((c, vec![(f, 1)]));
    }
    let mut repeated = dup_gcd(&f, &dup_diff(&f, 1, k), k)?;
    let mut remaining = dup_exquo(&f, &repeated, k)?;
    let mut factors = vec![];
    // The degree fits usize and is strictly less than the characteristic:
    // there cannot be a leftover pth power in the square-free decomposition.
    for m in 1.. {
        if dup_degree(&remaining) == 0 {
            break;
        }
        let next = dup_gcd(&repeated, &remaining, k)?;
        let distinct = dup_exquo(&remaining, &next, k)?;
        repeated = dup_exquo(&repeated, &next, k)?;
        remaining = next;
        for (group, d) in distinct_degrees(distinct, k, &p)? {
            let exponent =
                (p.pow(u32::try_from(d).map_err(|_| PolyError::Memory)?) - BigUint::one()) >> 1;
            for factor in equal_degree(group, d, &exponent, k)? {
                factors.push((factor, m));
            }
        }
    }
    factors.sort_by(|(a, m), (b, n)| {
        a.len().cmp(&b.len()).then(m.cmp(n)).then_with(|| {
            let residue = |c: &Coef| match c {
                Coef::Mod(n) => n.clone(),
                _ => unreachable!(),
            };
            a.iter().map(residue).cmp(b.iter().map(residue))
        })
    });
    Ok((c, factors))
}

fn pow_mod(f: &[Coef], exponent: &BigUint, modulus: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    let mut value = vec![k.one()];
    for i in (0..exponent.bits()).rev() {
        value = dup_rem(&dup_mul(&value, &value, k), modulus, k)?;
        if exponent.bit(i) {
            value = dup_rem(&dup_mul(&value, f, k), modulus, k)?;
        }
    }
    Ok(value)
}

fn distinct_degrees(mut f: Vec<Coef>, k: &Dom, p: &BigUint) -> PResult<Factors> {
    let x = vec![k.one(), k.zero()];
    let mut h = x.clone();
    let mut result = vec![];
    let mut d = 1i64;
    while 2 * d <= dup_degree(&f) {
        h = pow_mod(&h, p, &f, k)?;
        let g = dup_gcd(&dup_sub(&h, &x, k), &f, k)?;
        if dup_degree(&g) > 0 {
            f = dup_exquo(&f, &g, k)?;
            h = dup_rem(&h, &f, k)?;
            result.push((g, d as usize));
        }
        d += 1;
    }
    let degree = dup_degree(&f);
    if degree > 0 {
        result.push((f, degree as usize));
    }
    Ok(result)
}

fn equal_degree(f: Vec<Coef>, d: usize, exponent: &BigUint, k: &Dom) -> PResult<Vec<Vec<Coef>>> {
    let mut work = vec![f];
    let mut result = vec![];
    while let Some(f) = work.pop() {
        let degree = dup_degree(&f) as usize;
        if degree == d {
            result.push(f);
            continue;
        }
        let mut split = None;
        for _ in 0..128 {
            // Use two machine words per coefficient, covering the whole
            // supported modulus range, and never trust a failed split.
            let probe: Vec<_> = (0..degree)
                .map(|_| {
                    let words = gf_random(2, u64::MAX);
                    k.from_int(BigInt::from(
                        (u128::from(words[1]) << 64) | u128::from(words[2]),
                    ))
                })
                .collect();
            let h = pow_mod(&dup_strip(probe), exponent, &f, k)?;
            let g = dup_gcd(&dup_sub(&h, &[k.one()], k), &f, k)?;
            let n = dup_degree(&g) as usize;
            if n > 0 && n < degree && n.checked_rem(d) == Some(0) {
                split = Some(g);
                break;
            }
        }
        let g = split.ok_or_else(|| {
            PolyError::NotImplemented(
                "wide modular factor splitting exhausted its trial budget".into(),
            )
        })?;
        work.push(dup_exquo(&f, &g, k)?);
        work.push(g);
    }
    Ok(result)
}
