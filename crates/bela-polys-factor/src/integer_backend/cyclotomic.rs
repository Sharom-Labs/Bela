//! Exact binomials: avoid the generic FLINT or Wang path when the factors
//! are known cyclotomic polynomials.

use num_bigint::BigInt;
use num_traits::Zero as _;

use crate::densebasic::Dmp;
use crate::domain::{Coef, PResult};
use crate::factortools::{Factors, dup_zz_cyclotomic_factor, sort_dmp_factors};

fn unit_binomial<'a>(a: &'a Coef, b: &Coef) -> Option<(&'a BigInt, i64)> {
    let (Coef::Int(a), Coef::Int(b)) = (a, b) else {
        return None;
    };
    if a.is_zero() || a.magnitude() != b.magnitude() {
        return None;
    }
    Some((a, if a.sign() == b.sign() { 1 } else { -1 }))
}

fn factors(degree: usize, sign: i64) -> PResult<Vec<Vec<Coef>>> {
    let mut f = vec![Coef::int(0); degree + 1];
    f[0] = Coef::int(1);
    f[degree] = Coef::int(sign);
    Ok(dup_zz_cyclotomic_factor(&f)?.expect("monic unit binomial"))
}

pub(super) fn univariate(f: &[Coef]) -> PResult<Option<(Coef, Factors<Dmp>)>> {
    if f.len() < 3 {
        return Ok(None);
    }
    let [first, middle @ .., last] = f else {
        return Ok(None);
    };
    let Some((a, sign)) = unit_binomial(first, last) else {
        return Ok(None);
    };
    if !middle.iter().all(Coef::is_zero) || !crate::polyconfig::flag("USE_CYCLOTOMIC_FACTOR") {
        return Ok(None);
    }
    let mut fs: Factors<Dmp> = factors(f.len() - 1, sign)?
        .into_iter()
        .map(|p| (Dmp::L(p), 1))
        .collect();
    sort_dmp_factors(&mut fs);
    Ok(Some((Coef::Int(a.clone()), fs)))
}

pub(super) fn homogeneous(f: &Dmp) -> PResult<Option<(Coef, Factors<Dmp>)>> {
    let Dmp::N(rows) = f else { return Ok(None) };
    if rows.len() < 3 {
        return Ok(None);
    }
    let [Dmp::L(first), middle @ .., Dmp::L(last)] = rows.as_slice() else {
        return Ok(None);
    };
    let ([head], [tail, rest @ ..]) = (first.as_slice(), last.as_slice()) else {
        return Ok(None);
    };
    if rows.len() != last.len() {
        return Ok(None);
    }
    let Some((a, sign)) = unit_binomial(head, tail) else {
        return Ok(None);
    };
    if !middle
        .iter()
        .all(|r| matches!(r, Dmp::L(row) if row.is_empty()))
        || !rest.iter().all(Coef::is_zero)
        || !crate::polyconfig::flag("USE_CYCLOTOMIC_FACTOR")
    {
        return Ok(None);
    }
    // Each irreducible factor of t^n +/- 1 has a nonzero constant term.
    // Homogenization introduces no y factors, and dehomogenization sends
    // any proposed proper factors back to factors of that irreducible.
    let mut fs: Factors<Dmp> = factors(rows.len() - 1, sign)?
        .into_iter()
        .map(|p| {
            let rows = p
                .into_iter()
                .enumerate()
                .map(|(j, c)| {
                    if c.is_zero() {
                        Dmp::L(vec![])
                    } else {
                        let mut row = vec![Coef::int(0); j + 1];
                        row[0] = c;
                        Dmp::L(row)
                    }
                })
                .collect();
            (Dmp::N(rows), 1)
        })
        .collect();
    sort_dmp_factors(&mut fs);
    Ok(Some((Coef::Int(a.clone()), fs)))
}
