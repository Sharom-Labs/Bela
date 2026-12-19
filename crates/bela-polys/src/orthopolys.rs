//! The low-level generators of orthogonal polynomials, from
//! `sympy/polys/orthopolys.py`: dense coefficient lists (highest degree
//! first) over a domain `K`, computed with SymPy's recurrences and in its
//! order of operations, so floating-point and `EX` coefficients match too.

use crate::densearith::{
    dup_add, dup_lshift, dup_mul, dup_mul_ground, dup_sqr, dup_sub, dup_sub_ground, dup_sub_term,
};
use crate::domain::{Coef, Dom, PResult};

/// `a / b` in the field `K` (Python's `/` on domain elements).
fn div(k: &Dom, a: &Coef, b: &Coef) -> PResult<Coef> {
    k.exquo(a, b)
}

/// `dup_jacobi(n, a, b, K)`: the Jacobi polynomial `P_n^{(a,b)}(x)`.
pub fn dup_jacobi(n: usize, a: &Coef, b: &Coef, k: &Dom) -> PResult<Vec<Coef>> {
    if n < 1 {
        return Ok(vec![k.one()]);
    }
    let one = k.one();
    let two = k.from_int(2);
    let ab = k.add(a, b);
    let mut m2 = vec![k.one()];
    let mut m1 = vec![
        k.add(&div(k, &ab, &two)?, &one),
        div(k, &k.sub(a, b), &two)?,
    ];
    for i in 2..=n {
        let ki = k.from_int(i);
        let k2i = k.from_int(2 * i);
        // den = K(i)*(a + b + i)*(a + b + K(2)*i - K(2))
        let ab2i = k.add(&ab, &k2i);
        let den = k.mul(&k.mul(&ki, &k.add(&ab, &ki)), &k.sub(&ab2i, &two));
        let two_den = k.mul(&two, &den);
        // f0 = (a + b + K(2)*i - K.one) * (a*a - b*b) / (K(2)*den)
        let f0 = div(
            k,
            &k.mul(&k.sub(&ab2i, &one), &k.sub(&k.mul(a, a), &k.mul(b, b))),
            &two_den,
        )?;
        // f1 = (a + b + K(2)*i - K.one) * (a + b + K(2)*i - K(2))
        //      * (a + b + K(2)*i) / (K(2)*den)
        let f1 = div(
            k,
            &k.mul(&k.mul(&k.sub(&ab2i, &one), &k.sub(&ab2i, &two)), &ab2i),
            &two_den,
        )?;
        // f2 = (a + i - K.one)*(b + i - K.one)*(a + b + K(2)*i) / den
        let f2 = div(
            k,
            &k.mul(
                &k.mul(&k.sub(&k.add(a, &ki), &one), &k.sub(&k.add(b, &ki), &one)),
                &ab2i,
            ),
            &den,
        )?;
        let p0 = dup_mul_ground(&m1, &f0, k);
        let p1 = dup_mul_ground(&dup_lshift(&m1, 1, k), &f1, k);
        let p2 = dup_mul_ground(&m2, &f2, k);
        let next = dup_sub(&dup_add(&p0, &p1, k), &p2, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    Ok(m1)
}

/// `dup_gegenbauer(n, a, K)`: the Gegenbauer polynomial `C_n^{(a)}(x)`.
pub fn dup_gegenbauer(n: usize, a: &Coef, k: &Dom) -> PResult<Vec<Coef>> {
    if n < 1 {
        return Ok(vec![k.one()]);
    }
    let one = k.one();
    let two = k.from_int(2);
    let mut m2 = vec![k.one()];
    let mut m1 = vec![k.mul(&two, a), k.zero()];
    let a1 = k.sub(a, &one);
    for i in 2..=n {
        // K(2)*(a-K.one)/K(i)
        let q = div(k, &k.mul(&two, &a1), &k.from_int(i))?;
        let p1 = dup_mul_ground(&dup_lshift(&m1, 1, k), &k.add(&q, &two), k);
        let p2 = dup_mul_ground(&m2, &k.add(&q, &one), k);
        let next = dup_sub(&p1, &p2, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    Ok(m1)
}

/// `dup_chebyshevt(n, K)`: the Chebyshev polynomial of the first kind.
pub fn dup_chebyshevt(n: usize, k: &Dom) -> Vec<Coef> {
    if n < 1 {
        return vec![k.one()];
    }
    if n < 64 {
        return dup_chebyshevt_rec(n, k);
    }
    dup_chebyshevt_prod(n, k)
}

/// `_dup_chebyshevt_rec(n, K)`: `T_n = 2*x*T_{n-1} - T_{n-2}`.
fn dup_chebyshevt_rec(n: usize, k: &Dom) -> Vec<Coef> {
    let two = k.from_int(2);
    let mut m2 = vec![k.one()];
    let mut m1 = vec![k.one(), k.zero()];
    for _ in 0..n - 1 {
        let next = dup_sub(&dup_mul_ground(&dup_lshift(&m1, 1, k), &two, k), &m2, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    m1
}

/// `_dup_chebyshevt_prod(n, K)`: `T_{2n} = 2*T_n**2 - 1` and
/// `T_{2n+1} = 2*T_{n+1}*T_n - x`.
fn dup_chebyshevt_prod(n: usize, k: &Dom) -> Vec<Coef> {
    let two = k.from_int(2);
    let one = k.one();
    let mut m2 = vec![k.one(), k.zero()];
    let mut m1 = vec![k.from_int(2), k.zero(), k.neg(&one)];
    let bits = format!("{n:b}");
    for bit in bits.chars().skip(1) {
        let c = dup_sub_term(&dup_mul_ground(&dup_mul(&m1, &m2, k), &two, k), &one, 1, k);
        if bit == '1' {
            let s = dup_sub_ground(&dup_mul_ground(&dup_sqr(&m1, k), &two, k), &one, k);
            m2 = c;
            m1 = s;
        } else {
            let s = dup_sub_ground(&dup_mul_ground(&dup_sqr(&m2, k), &two, k), &one, k);
            m2 = s;
            m1 = c;
        }
    }
    m2
}

/// `dup_chebyshevu(n, K)`: the Chebyshev polynomial of the second kind.
pub fn dup_chebyshevu(n: usize, k: &Dom) -> Vec<Coef> {
    if n < 1 {
        return vec![k.one()];
    }
    let two = k.from_int(2);
    let mut m2 = vec![k.one()];
    let mut m1 = vec![k.from_int(2), k.zero()];
    for _ in 2..=n {
        let next = dup_sub(&dup_mul_ground(&dup_lshift(&m1, 1, k), &two, k), &m2, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    m1
}

/// `dup_hermite(n, K)`: the (physicists') Hermite polynomial `H_n(x)`.
pub fn dup_hermite(n: usize, k: &Dom) -> Vec<Coef> {
    if n < 1 {
        return vec![k.one()];
    }
    let two = k.from_int(2);
    let mut m2 = vec![k.one()];
    let mut m1 = vec![k.from_int(2), k.zero()];
    for i in 2..=n {
        let a = dup_lshift(&m1, 1, k);
        let b = dup_mul_ground(&m2, &k.from_int(i - 1), k);
        let next = dup_mul_ground(&dup_sub(&a, &b, k), &two, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    m1
}

/// `dup_hermite_prob(n, K)`: the probabilists' Hermite polynomial
/// `He_n(x)`.
pub fn dup_hermite_prob(n: usize, k: &Dom) -> Vec<Coef> {
    if n < 1 {
        return vec![k.one()];
    }
    let mut m2 = vec![k.one()];
    let mut m1 = vec![k.one(), k.zero()];
    for i in 2..=n {
        let a = dup_lshift(&m1, 1, k);
        let b = dup_mul_ground(&m2, &k.from_int(i - 1), k);
        let next = dup_sub(&a, &b, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    m1
}

/// `dup_legendre(n, K)`: the Legendre polynomial `P_n(x)` (`K` is `QQ`).
pub fn dup_legendre(n: usize, k: &Dom) -> PResult<Vec<Coef>> {
    if n < 1 {
        return Ok(vec![k.one()]);
    }
    let mut m2 = vec![k.one()];
    let mut m1 = vec![k.one(), k.zero()];
    for i in 2..=n {
        // K(2*i-1, i) and K(i-1, i)
        let c1 = div(k, &k.from_int(2 * i - 1), &k.from_int(i))?;
        let c2 = div(k, &k.from_int(i - 1), &k.from_int(i))?;
        let a = dup_mul_ground(&dup_lshift(&m1, 1, k), &c1, k);
        let b = dup_mul_ground(&m2, &c2, k);
        let next = dup_sub(&a, &b, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    Ok(m1)
}

/// `dup_laguerre(n, alpha, K)`: the Laguerre polynomial
/// `L_n^{(alpha)}(x)`.
pub fn dup_laguerre(n: usize, alpha: &Coef, k: &Dom) -> PResult<Vec<Coef>> {
    let one = k.one();
    let two = k.from_int(2);
    let mut m2 = vec![k.zero()];
    let mut m1 = vec![k.one()];
    let a1 = k.sub(alpha, &one);
    for i in 1..=n {
        let ki = k.from_int(i);
        let q = div(k, &a1, &ki)?;
        // [-K.one/K(i), (alpha-K.one)/K(i) + K(2)]
        let g = vec![div(k, &k.neg(&one), &ki)?, k.add(&q, &two)];
        let a = dup_mul(&m1, &g, k);
        let b = dup_mul_ground(&m2, &k.add(&q, &one), k);
        let next = dup_sub(&a, &b, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    Ok(m1)
}

/// `dup_spherical_bessel_fn(n, K)`: the coefficients of `fn(n, z)` in
/// `1/z`.
pub fn dup_spherical_bessel_fn(n: usize, k: &Dom) -> Vec<Coef> {
    if n < 1 {
        return vec![k.one(), k.zero()];
    }
    let mut m2 = vec![k.one()];
    let mut m1 = vec![k.one(), k.zero()];
    for i in 2..=n {
        let c = k.from_int(2 * i as i64 - 1);
        let next = dup_sub(&dup_mul_ground(&dup_lshift(&m1, 1, k), &c, k), &m2, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    dup_lshift(&m1, 1, k)
}

/// `dup_spherical_bessel_fn_minus(n, K)`: the coefficients of `fn(-n, z)`.
pub fn dup_spherical_bessel_fn_minus(n: usize, k: &Dom) -> Vec<Coef> {
    let mut m2 = vec![k.one(), k.zero()];
    let mut m1 = vec![k.zero()];
    for i in 2..=n {
        let c = k.from_int(3 - 2 * i as i64);
        let next = dup_sub(&dup_mul_ground(&dup_lshift(&m1, 1, k), &c, k), &m2, k);
        m2 = std::mem::replace(&mut m1, next);
    }
    m1
}

#[cfg(test)]
#[path = "orthopolys/tests.rs"]
mod tests;
