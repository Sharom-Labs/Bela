//! `n`th power residues and `n`th roots modulo `m`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use super::dlog::discrete_log;
use super::is_quad_residue;
use super::sqrt::sqrt_mod_all;
use crate::NResult;
use crate::factor::factorint;
use crate::modular::{crt1, crt2};
use crate::util::{big, bit_scan1, invert, modpow, pow_mod, remove};

fn is_nthpow_residue_prime_power(a: &BigInt, n: &BigInt, p: &BigInt, k: u64) -> bool {
    let mut a = a.clone();
    let mut k = k as i64;
    while (&a % p).is_zero() {
        a %= num_traits::pow(p.clone(), k.max(0) as usize);
        if a.is_zero() {
            return true;
        }
        let (q, mu) = remove(&a, p);
        a = q;
        if !(BigInt::from(mu) % n).is_zero() {
            return false;
        }
        k -= mu as i64;
    }
    let pk = num_traits::pow(p.clone(), k.max(0) as usize);
    if *p != big(2) {
        let f: BigInt = num_traits::pow(p.clone(), (k - 1).max(0) as usize) * (p - 1);
        return modpow(&a, &(&f / f.gcd(n)), &pk) == BigInt::one() % &pk;
    }
    if n.is_odd() {
        return true;
    }
    let c = (bit_scan1(n) as i64 + 2).min(k);
    (a % (BigInt::one() << c.max(0))).is_one() || c <= 0
}

/// `is_nthpow_residue(a, n, m)`.
pub fn is_nthpow_residue(a: &BigInt, n: &BigInt, m: &BigInt) -> NResult<bool> {
    if *m <= BigInt::zero() {
        return Err("m must be > 0".into());
    }
    if *n < BigInt::zero() {
        return Err("n must be >= 0".into());
    }
    let a = a.mod_floor(m);
    if n.is_zero() {
        if m.is_one() {
            return Ok(false);
        }
        return Ok(a.is_one());
    }
    if a.is_zero() || n.is_one() {
        return Ok(true);
    }
    if *n == big(2) {
        return is_quad_residue(&a, m);
    }
    Ok(factorint(m)
        .into_iter()
        .all(|(p, e)| is_nthpow_residue_prime_power(&a, n, &p, e as u64)))
}

/// `_nthroot_mod1(s, q, p, all_roots=True)`: the sorted `q`th roots of `s`
/// modulo the prime `p`, `q | p - 1`.
fn nthroot_mod1(s: &BigInt, q: &BigInt, p: &BigInt) -> NResult<Vec<BigInt>> {
    let g = super::primitive_root_prime_iter_first(p);
    let pm1: BigInt = p - 1;
    let mut r = s.clone();
    for (qx, ex) in factorint(q) {
        let mut f: BigInt = &pm1 / num_traits::pow(qx.clone(), ex as usize);
        while (&f % &qx).is_zero() {
            f /= &qx;
        }
        let z = &f * invert(&(-&f), &qx).ok_or("not invertible")?;
        let x: BigInt = (1 + &z) / &qx;
        let mut t = discrete_log(p, &modpow(&r, &f, p), &modpow(&g, &(&f * &qx), p), None)?;
        for _ in 0..ex {
            let e = (-&z * &t).mod_floor(&pm1);
            r = (modpow(&r, &x, p) * modpow(&g, &e, p)) % p;
            t /= &qx;
        }
    }
    let mut res = vec![r.clone()];
    let h = modpow(&g, &(&pm1 / q), p);
    let mut hx = r;
    let qn = q.to_u64().ok_or("q too large")?;
    for _ in 1..qn {
        hx = (&hx * &h) % p;
        res.push(hx.clone());
    }
    res.sort();
    Ok(res)
}

/// `_nthroot_mod_prime_power(a, n, p, k)`: the sorted `n`th roots of `a`
/// modulo `p**k`.
pub fn nthroot_mod_prime_power(a: &BigInt, n: &BigInt, p: &BigInt, k: u64) -> NResult<Vec<BigInt>> {
    if !is_nthpow_residue_prime_power(a, n, p, k) {
        return Ok(vec![]);
    }
    let a_mod_p = a.mod_floor(p);
    let pm1: BigInt = p - 1;
    let base_roots: Vec<BigInt> = if a_mod_p.is_zero() {
        vec![BigInt::zero()]
    } else if (&pm1 % n).is_zero() {
        nthroot_mod1(&a_mod_p, n, p)?
    } else {
        // The roots of x**gcd(n, p - 1) = a', by the Euclidean algorithm
        // on exponents.
        let (mut am, mut pa, mut b, mut pb) = (a_mod_p, n.clone(), BigInt::one(), pm1.clone());
        if pa < pb {
            std::mem::swap(&mut am, &mut b);
            std::mem::swap(&mut pa, &mut pb);
        }
        while !pb.is_zero() {
            let (q, pc) = pa.div_rem(&pb);
            let c = (pow_mod(&b, &-q, p).ok_or("not invertible")? * &am) % p;
            pa = pb;
            pb = pc;
            am = b;
            b = c;
        }
        if pa.is_one() {
            vec![am]
        } else if pa == big(2) {
            sqrt_mod_all(&am, p)
        } else {
            nthroot_mod1(&am, &pa, p)?
        }
    };
    if k == 1 {
        return Ok(base_roots);
    }
    let pk = num_traits::pow(p.clone(), k as usize);
    let a = a.mod_floor(&pk);
    let mut tot: Vec<BigInt> = vec![];
    for root in base_roots {
        let diff = (modpow(&root, &(n - 1), p) * n) % p;
        let mut new_base = p.clone();
        if !diff.is_zero() {
            let m_inv = invert(&diff, p).ok_or("not invertible")?;
            let mut root = root;
            for _ in 1..k {
                new_base *= p;
                let tmp = (modpow(&root, n, &new_base) - &a) * &m_inv;
                root = (root - tmp).mod_floor(&new_base);
            }
            tot.push(root);
        } else {
            let mut roots_in_base = vec![root];
            for _ in 1..k {
                new_base *= p;
                let step: BigInt = &new_base / p;
                let mut new_roots = Vec::new();
                let target = a.mod_floor(&new_base);
                for k_ in &roots_in_base {
                    if modpow(k_, n, &new_base) != target {
                        continue;
                    }
                    // Each old root is in [0, step). Its p lifts are
                    // k_ + j*step, all in [0, new_base), and distinct
                    // even across old roots (reduce modulo step).
                    // No hashing, deduplication or modular division needed.
                    let mut lifted = k_.clone();
                    while lifted < new_base {
                        new_roots.push(lifted.clone());
                        lifted += &step;
                    }
                }
                roots_in_base = new_roots;
            }
            tot.extend(roots_in_base);
        }
    }
    tot.sort();
    tot.dedup();
    Ok(tot)
}

/// `nthroot_mod(a, n, p, all_roots=True)`: the sorted `n`th roots of `a`
/// modulo `p`.
pub fn nthroot_mod(a: &BigInt, n: &BigInt, p: &BigInt) -> NResult<Vec<BigInt>> {
    if *n < BigInt::one() {
        return Err("n should be positive".into());
    }
    if *p < BigInt::one() {
        return Err("p should be positive".into());
    }
    let a = a.mod_floor(p);
    if n.is_one() {
        return Ok(vec![a]);
    }
    if *n == big(2) {
        return Ok(sqrt_mod_all(&a, p));
    }
    let mut base: Vec<Vec<BigInt>> = vec![];
    let mut ms: Vec<BigInt> = vec![];
    for (q, e) in factorint(p) {
        let roots = nthroot_mod_prime_power(&a, n, &q, e as u64)?;
        if roots.is_empty() {
            return Ok(vec![]);
        }
        ms.push(num_traits::pow(q, e as usize));
        base.push(roots);
    }
    let (mm, es, ss) = crt1(&ms);
    let mut combos: Vec<Vec<BigInt>> = vec![vec![]];
    for vs in &base {
        let mut next = vec![];
        for c in &combos {
            for x in vs {
                let mut c = c.clone();
                c.push(x.clone());
                next.push(c);
            }
        }
        combos = next;
    }
    let mut ret: Vec<BigInt> = combos.iter().map(|u| crt2(&ms, u, &mm, &es, &ss)).collect();
    ret.sort();
    ret.dedup();
    Ok(ret)
}

#[cfg(test)]
#[path = "nthroot/lifting_tests.rs"]
mod lifting_tests;
