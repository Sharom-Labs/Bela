//! Recursive modular evaluation/interpolation for resultants over ZZ.
use super::*;
use crate::{densearith as da, densebasic as db, densetools as dt};
use num_traits::{One, Zero};

/// Resultant modulo `p`, with symmetric ZZ representatives. At level zero the
/// scalar is represented as a constant dense polynomial (empty for zero).
/// Unlike reducing an exact resultant, this preserves unlucky-image failures.
pub fn dmp_zz_modular_resultant(f: &Dmp, g: &Dmp, p: &BigInt, u: usize, k: &Dom) -> PResult<Dmp> {
    if *k != Dom::ZZ {
        return Err(PolyError::Domain("modular ZZ resultant requires ZZ".into()));
    }
    let symmetric = |a: BigInt| -> PResult<Coef> {
        if p.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        let a = a.mod_floor(p);
        Ok(Coef::Int(if a <= p.div_floor(&BigInt::from(2)) {
            a
        } else {
            a - p
        }))
    };
    if u == 0 {
        let (r, _) = dup_prs_resultant(f.leaf(), g.leaf(), k)?;
        let r = symmetric(r.as_int().clone())?;
        return Ok(Dmp::L(if r.is_zero() { vec![] } else { vec![r] }));
    }
    let v = u - 1;
    let mut result = db::dmp_zero(v);
    if db::dmp_zero_p(f, u) || db::dmp_zero_p(g, u) {
        return Ok(result);
    }
    let n = db::dmp_degree(f, u);
    let m = db::dmp_degree(g, u);
    let bound = n * db::dmp_degree_in(g, 1, u) + m * db::dmp_degree_in(f, 1, u);
    let mut interpolation = vec![k.one()];
    let mut a = BigInt::from(-1);
    let modulus = Coef::Int(p.clone());
    while db::dup_degree(&interpolation) <= bound {
        let (f_image, g_image) = loop {
            a += BigInt::one();
            if &a == p {
                return Err(PolyError::Other("HomomorphismFailed: no luck".into()));
            }
            let point = symmetric(a.clone())?;
            let f_image = dt::dmp_eval_in(f, &point, 1, u, k)?;
            if db::dmp_degree(&f_image, v) != n {
                continue;
            }
            let g_image = dt::dmp_eval_in(g, &point, 1, u, k)?;
            if db::dmp_degree(&g_image, v) == m {
                break (f_image, g_image);
            }
        };
        let r = dmp_zz_modular_resultant(&f_image, &g_image, p, v, k)?;
        let point = Coef::Int(a.clone());
        let (r, e) = if v == 0 {
            (
                r,
                Dmp::L({
                    let e = dt::dup_eval(result.leaf(), &point, k);
                    if e.is_zero() { vec![] } else { vec![e] }
                }),
            )
        } else {
            (
                Dmp::N(vec![r]),
                Dmp::N(vec![dt::dmp_eval(&result, &point, v, k)]),
            )
        };
        let inverse = k.invert(&dt::dup_eval(&interpolation, &point, k), &modulus)?;
        let basis = db::dmp_raise(
            &Dmp::L(da::dup_mul_ground(&interpolation, &inverse, k)),
            v,
            0,
        );
        let correction = da::dmp_mul(&basis, &da::dmp_sub(&r, &e, v, k), v, k);
        result = dt::dmp_ground_trunc(&da::dmp_add(&result, &correction, v, k), &modulus, v, k)?;
        interpolation = dt::dup_trunc(
            &da::dup_mul(&interpolation, &[k.one(), Coef::Int(-&a)], k),
            &modulus,
            k,
        )?;
    }
    Ok(result)
}

#[cfg(test)]
#[path = "modular/tests.rs"]
mod tests;
