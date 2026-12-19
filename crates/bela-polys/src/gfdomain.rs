//! Dense polynomials over `GF(p)` through `galoistools`: SymPy's
//! `dup_gf_factor`, `dup_gf_sqf_list` and `dup_gf_sqf_part`, which run the
//! `gf_*` algorithms on the coefficients' integers.

use num_bigint::BigInt;
use num_traits::ToPrimitive;

use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::galoistools::{self as gf, Gf};

mod wide;

/// `[(factor, multiplicity)]`.
type Factors = Vec<(Vec<Coef>, usize)>;

fn modulus(k: &Dom) -> PResult<u64> {
    match k {
        Dom::FF(f) => {
            f.p.to_u64()
                .ok_or_else(|| PolyError::NotImplemented(format!("GF({}) is too large", f.p)))
        }
        _ => Err(PolyError::Domain(format!(
            "expected a finite field, got {}",
            k.name()
        ))),
    }
}

/// The coefficients' integers in `[0, p)`.
fn to_gf(f: &[Coef]) -> Gf {
    // Source dup_convert(K, K.dom) strips leading zeros before gf_* runs.
    gf::gf_strip(
        f.iter()
            .map(|c| match c {
                Coef::Mod(m) => m.to_u64().unwrap_or(0),
                _ => panic!("an element of GF(p)"),
            })
            .collect(),
    )
}

fn from_gf(f: &[u64], k: &Dom) -> Vec<Coef> {
    f.iter().map(|&c| k.from_int(BigInt::from(c))).collect()
}

/// `dup_gf_factor(f, K)`.
pub fn dup_gf_factor(f: &[Coef], k: &Dom) -> PResult<(Coef, Factors)> {
    if let Dom::FF(field) = k
        && field.p.to_u64().is_none()
    {
        return wide::factor(f, k, field);
    }
    let p = modulus(k)?;
    let (c, fs) = gf::gf_factor(&to_gf(f), p)?;
    let fs = fs.into_iter().map(|(g, m)| (from_gf(&g, k), m)).collect();
    Ok((k.from_int(BigInt::from(c)), fs))
}

/// `dup_gf_sqf_list(f, K, all)`.
pub fn dup_gf_sqf_list(f: &[Coef], k: &Dom, all: bool) -> PResult<(Coef, Factors)> {
    if all {
        return Err(PolyError::Value("'all=True' is not supported yet".into()));
    }
    let p = modulus(k)?;
    let (c, fs) = gf::gf_sqf_list(&to_gf(f), p)?;
    let fs = fs.into_iter().map(|(g, m)| (from_gf(&g, k), m)).collect();
    Ok((k.from_int(BigInt::from(c)), fs))
}

/// `dup_gf_sqf_part(f, K)`.
pub fn dup_gf_sqf_part(f: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    let p = modulus(k)?;
    Ok(from_gf(&gf::gf_sqf_part(&to_gf(f), p)?, k))
}

/// `dmp_gf_*` with several variables.
pub fn multivariate() -> PolyError {
    PolyError::NotImplemented("multivariate polynomials over finite fields".into())
}

#[cfg(test)]
#[path = "gfdomain/tests.rs"]
mod tests;
