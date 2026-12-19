//! Polynomial congruences `f(x) = 0 (mod m)`: linear and quadratic ones in
//! closed form, others by roots modulo each prime lifted to prime powers
//! (SymPy's `gf_csolve`).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use super::sqrt::sqrt_mod_all;
use crate::NResult;
use crate::factor::factorint;
use crate::modular::gf_crt;
use crate::util::{big, gcdext, invert};

/// `linear_congruence(a, b, m)`: the `x` modulo `m` with `a*x = b`.
pub fn linear_congruence(a: &BigInt, b: &BigInt, m: &BigInt) -> Vec<BigInt> {
    if a.mod_floor(m).is_zero() {
        if b.mod_floor(m).is_zero() {
            let mut v = vec![];
            let mut i = BigInt::zero();
            while i < *m {
                v.push(i.clone());
                i += 1;
            }
            return v;
        }
        return vec![];
    }
    // gcdex(a, m) = (r, s, g) with r*a + s*m = g, g = gcd(a, m) > 0.
    let (g, r, _) = gcdext(a, m);
    if !b.mod_floor(&g).is_zero() {
        return vec![];
    }
    let gu = g.to_u64().unwrap_or(0);
    (0..gu)
        .map(|t| (&r * b / &g + BigInt::from(t) * m / &g).mod_floor(m))
        .collect()
}

/// `quadratic_congruence(a, b, c, n)`: the sorted roots of
/// `a*x**2 + b*x + c` modulo `n > 1`.
pub fn quadratic_congruence(
    a: &BigInt,
    b: &BigInt,
    c: &BigInt,
    n: &BigInt,
) -> NResult<Vec<BigInt>> {
    if *n <= BigInt::one() {
        return Err("n should be an integer greater than 1".into());
    }
    let a = a.mod_floor(n);
    let mut b = b.mod_floor(n);
    let mut c = c.mod_floor(n);
    if a.is_zero() {
        return Ok(linear_congruence(&b, &-c, n));
    }
    if *n == big(2) {
        let mut roots = vec![];
        if c.is_zero() {
            roots.push(BigInt::zero());
        }
        if (&b + &c).is_odd() {
            roots.push(BigInt::one());
        }
        return Ok(roots);
    }
    if (BigInt::from(2) * &a).gcd(n).is_one() {
        let inv_a = invert(&a, n).ok_or("not invertible")?;
        b *= &inv_a;
        c *= &inv_a;
        if b.is_odd() {
            b += n;
        }
        b >>= 1;
        let mut v: Vec<BigInt> = sqrt_mod_all(&(&b * &b - &c), n)
            .into_iter()
            .map(|i| (i - &b).mod_floor(n))
            .collect();
        v.sort();
        return Ok(v);
    }
    let mut res: Vec<BigInt> = vec![];
    let two_a: BigInt = 2 * &a;
    for i in sqrt_mod_all(&(&b * &b - 4 * &a * &c), &(4 * &a * n)) {
        let (q, rem) = (i - &b).div_mod_floor(&two_a);
        if rem.is_zero() {
            res.push(q.mod_floor(n));
        }
    }
    res.sort();
    res.dedup();
    Ok(res)
}

fn eval_mod(f: &[BigInt], x: &BigInt, m: &BigInt) -> BigInt {
    let mut v = BigInt::zero();
    for c in f {
        v = (v * x + c).mod_floor(m);
    }
    v
}

fn eval(f: &[BigInt], x: &BigInt) -> BigInt {
    let mut v = BigInt::zero();
    for c in f {
        v = v * x + c;
    }
    v
}

fn diff(f: &[BigInt]) -> Vec<BigInt> {
    let d = f.len().saturating_sub(1);
    f.iter()
        .take(d)
        .enumerate()
        .map(|(i, c)| c * BigInt::from(d - i))
        .collect()
}

/// The roots of `f` modulo the prime `p`, sorted.
fn csolve_prime_roots(f: &[BigInt], p: &BigInt) -> Vec<BigInt> {
    let mut v = vec![];
    let mut i = BigInt::zero();
    while i < *p {
        if eval_mod(f, &i, p).is_zero() {
            v.push(i.clone());
        }
        i += 1;
    }
    v
}

/// `csolve_prime(f, p, e)`: the roots of `f` modulo `p**e`, sorted.
fn csolve_prime(f: &[BigInt], p: &BigInt, e: u64) -> Vec<BigInt> {
    let x1 = csolve_prime_roots(f, p);
    if e == 1 {
        return x1;
    }
    let fd = diff(f);
    let mut out = vec![];
    let mut stack: Vec<(BigInt, u64)> = x1.into_iter().map(|x| (x, 1)).collect();
    while let Some((x, s)) = stack.pop() {
        if s == e {
            out.push(x);
            continue;
        }
        let ps = num_traits::pow(p.clone(), s as usize);
        let alpha = eval(&fd, &x);
        let beta = (-eval(f, &x)).div_floor(&ps);
        for v in linear_congruence(&alpha, &beta, p) {
            stack.push((&x + v * &ps, s + 1));
        }
    }
    out.sort();
    out
}

/// `gf_csolve(f, n)`: the sorted roots of the integer polynomial `f`
/// (coefficients from the leading one) modulo `n`.
pub fn csolve(f: &[BigInt], n: &BigInt) -> Vec<BigInt> {
    let fs = factorint(n);
    let xs: Vec<Vec<BigInt>> = fs
        .iter()
        .map(|(p, e)| csolve_prime(f, p, *e as u64))
        .collect();
    let ms: Vec<BigInt> = fs
        .iter()
        .map(|(p, e)| num_traits::pow(p.clone(), *e as usize))
        .collect();
    let mut perms: Vec<Vec<BigInt>> = vec![vec![]];
    for pool in &xs {
        let mut next = vec![];
        for x in &perms {
            for y in pool {
                let mut x = x.clone();
                x.push(y.clone());
                next.push(x);
            }
        }
        perms = next;
    }
    let mut v: Vec<BigInt> = perms.iter().map(|u| gf_crt(u, &ms)).collect();
    v.sort();
    v
}
