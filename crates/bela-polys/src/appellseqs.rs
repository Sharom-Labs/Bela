//! Appell sequences (`sympy/polys/appellseqs.py`): the Bernoulli, central
//! Bernoulli, Genocchi, Euler and Andre polynomials. Each is built by
//! integrating `i*p` (an Appell sequence's derivative is `n` times its
//! predecessor) and fixing the constant term by the sequence's symmetry.

use num_bigint::BigInt;
use num_rational::BigRational;

use crate::densearith::{dup_mul_ground, dup_quo_ground, dup_sub_ground};
use crate::densetools::{dup_eval, dup_integrate};
use crate::domain::{Coef, Dom, PResult};

fn int(n: usize) -> Coef {
    Coef::Int(BigInt::from(n))
}

fn rat(n: BigInt, d: BigInt) -> Coef {
    Coef::Rat(BigRational::new(n, d))
}

/// `p -> integral(i*p)`.
fn step(p: &[Coef], i: usize, k: &Dom) -> PResult<Vec<Coef>> {
    let c = k.convert_from(&int(i), &Dom::ZZ)?;
    dup_integrate(&dup_mul_ground(p, &c, k), 1, k)
}

/// `dup_bernoulli(n, K)`: `B_n(x)`, the constant term fixed by
/// `B_i(1/2) = (2^(1-i) - 1) B_i`.
pub fn dup_bernoulli(n: usize, k: &Dom) -> PResult<Vec<Coef>> {
    if n < 1 {
        return Ok(vec![k.one()]);
    }
    let half = k.convert_from(&rat(1.into(), 2.into()), &Dom::QQ)?;
    let mut p = vec![k.one(), k.neg(&half)];
    for i in 2..=n {
        p = step(&p, i, k)?;
        if i % 2 == 0 {
            let f = k.convert_from(
                &rat(BigInt::from(1) << (i - 1), (BigInt::from(1) << i) - 1),
                &Dom::QQ,
            )?;
            p = dup_sub_ground(&p, &k.mul(&dup_eval(&p, &half, k), &f), k);
        }
    }
    Ok(p)
}

/// `dup_bernoulli_c(n, K)`: the central Bernoulli polynomial.
pub fn dup_bernoulli_c(n: usize, k: &Dom) -> PResult<Vec<Coef>> {
    let mut p = vec![k.one()];
    for i in 1..=n {
        p = step(&p, i, k)?;
        if i % 2 == 0 {
            let f = k.convert_from(
                &rat((BigInt::from(1) << (i - 1)) - 1, (BigInt::from(1) << i) - 1),
                &Dom::QQ,
            )?;
            p = dup_sub_ground(&p, &k.mul(&dup_eval(&p, &k.one(), k), &f), k);
        }
    }
    Ok(p)
}

/// `dup_genocchi(n, K)`: `G_n(x)`, of degree `n - 1`.
pub fn dup_genocchi(n: usize, k: &Dom) -> PResult<Vec<Coef>> {
    if n < 1 {
        return Ok(vec![k.zero()]);
    }
    let two = k.convert_from(&int(2), &Dom::ZZ)?;
    let mut p = vec![k.neg(&k.one())];
    for i in 2..=n {
        p = step(&p, i, k)?;
        if i % 2 == 0 {
            p = dup_sub_ground(&p, &k.quo(&dup_eval(&p, &k.one(), k), &two)?, k);
        }
    }
    Ok(p)
}

/// `dup_euler(n, K)`: `E_n(x) = G_(n+1)(x) / -(n+1)`.
pub fn dup_euler(n: usize, k: &Dom) -> PResult<Vec<Coef>> {
    let g = dup_genocchi(n + 1, &Dom::ZZ)?;
    let g: Vec<Coef> = g
        .iter()
        .map(|c| k.convert_from(c, &Dom::ZZ))
        .collect::<PResult<_>>()?;
    let d = k.convert_from(&Coef::Int(-BigInt::from(n + 1)), &Dom::ZZ)?;
    dup_quo_ground(&g, &d, k)
}

/// `dup_andre(n, K)`: the Andre (Swiss-knife) polynomial.
pub fn dup_andre(n: usize, k: &Dom) -> PResult<Vec<Coef>> {
    let mut p = vec![k.one()];
    for i in 1..=n {
        p = step(&p, i, k)?;
        if i % 2 == 0 {
            p = dup_sub_ground(&p, &dup_eval(&p, &k.one(), k), k);
        }
    }
    Ok(p)
}
