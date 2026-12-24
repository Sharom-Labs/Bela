//! Discrete logarithms: trial multiplication, baby-step giant-step,
//! Pollard's rho, index calculus and Pohlig-Hellman, chosen as SymPy's
//! `discrete_log` chooses.

use std::collections::HashMap;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use super::n_order;
use crate::NResult;
use crate::factor::factorint;
use crate::generate::primes_in;
use crate::modular::crt;
use crate::primetest::isprime;
use crate::rng::PyRandom;
use crate::util::PowMod as _;
use crate::util::{WordModulus, WordMultiplier, big, invert, isqrt, ln, pow_mod};

const NO_LOG: &str = "Log does not exist";

/// `_discrete_log_trial_mul(n, a, b, order)`.
pub fn discrete_log_trial_mul(
    n: &BigInt,
    a: &BigInt,
    b: &BigInt,
    order: Option<&BigInt>,
) -> NResult<BigInt> {
    let a = a.mod_floor(n);
    let b = b.mod_floor(n);
    let order = order.cloned().unwrap_or_else(|| n.clone());
    let mut x = BigInt::one();
    let mut i = BigInt::zero();
    while i < order {
        if x == a {
            return Ok(i);
        }
        x = (x * &b) % n;
        i += 1;
    }
    Err(NO_LOG.into())
}

/// `_discrete_log_shanks_steps(n, a, b, order)`.
pub fn discrete_log_shanks_steps(
    n: &BigInt,
    a: &BigInt,
    b: &BigInt,
    order: Option<&BigInt>,
) -> NResult<BigInt> {
    let a = a.mod_floor(n);
    let b = b.mod_floor(n);
    let order = match order {
        Some(o) => o.clone(),
        None => n_order(&b, n)?,
    };
    let m: BigInt = isqrt(&order) + 1u32;
    let mu = m.to_u64().ok_or("order too large")?;
    if let (Some(nu), Some(mm)) = (word(n), word(&m)) {
        let z = pow_mod(&b, &-&m, n).ok_or("base is not invertible for the given modulus")?;
        let (a, b, z) = (word(&a).unwrap(), word(&b).unwrap(), word(&z).unwrap());
        return shanks_u64(nu, a, b, z, mu)
            .map(|(i, j)| BigInt::from(i) * mm + j)
            .ok_or_else(|| NO_LOG.into());
    }
    let mut t: HashMap<BigInt, u64> = HashMap::new();
    let mut x = BigInt::one();
    for i in 0..mu {
        t.insert(x.clone(), i);
        x = (x * &b) % n;
    }
    let z = pow_mod(&b, &-&m, n).ok_or("base is not invertible for the given modulus")?;
    let mut x = a;
    for i in 0..mu {
        if let Some(&j) = t.get(&x) {
            return Ok(BigInt::from(i) * &m + j);
        }
        x = (x * &z) % n;
    }
    Err(NO_LOG.into())
}

/// A value below 2^63 as a machine word: products of two fit in a u128,
/// so the hot loops below run without allocating.
fn word(v: &BigInt) -> Option<u64> {
    v.to_u64().filter(|&w| w < 1 << 63)
}

/// The two Shanks loops of `discrete_log_shanks_steps` on machine words:
/// `(i, j)` with `a * z^i == b^j`.
fn shanks_u64(n: u64, a: u64, b: u64, z: u64, m: u64) -> Option<(u64, u64)> {
    let modulus = WordModulus::new(n);
    let mut t: HashMap<u64, u64> = HashMap::with_capacity(m as usize);
    let mut x = 1;
    let step_b = modulus.fixed(b);
    for i in 0..m {
        t.insert(x, i); // later indices win, as in the BigInt loop
        x = step_b.mul(x);
    }
    let mut x = a;
    let step_z = modulus.fixed(z);
    for i in 0..m {
        if let Some(&j) = t.get(&x) {
            return Some((i, j));
        }
        x = step_z.mul(x);
    }
    None
}

/// One step of the same Pollard-rho walk as `rho_step`, on machine words.
fn rho_step_u64(s: &mut [u64; 3], modulus: WordModulus, order: u64, a: u64, b: u64) {
    rho_word_step(s, order, |x, partition| {
        let factor = if partition == 1 {
            x
        } else if partition == 0 {
            a
        } else {
            b
        };
        modulus.mul(x, factor)
    });
}

#[inline]
fn rho_step_fixed(
    s: &mut [u64; 3],
    modulus: WordModulus,
    order: u64,
    factors: &[WordMultiplier; 2],
) {
    rho_word_step(s, order, |x, partition| {
        if partition == 1 {
            modulus.mul(x, x)
        } else {
            factors[usize::from(partition == 2)].mul(x)
        }
    });
}

#[inline]
fn rho_word_step(s: &mut [u64; 3], order: u64, product: impl FnOnce(u64, u64) -> u64) {
    // Exponents are already reduced, and order < 2^63. Their sums fit
    // a word and need at most one subtraction, not a u128 division.
    let add = |x: u64, y: u64| {
        let sum = x + y;
        if sum >= order { sum - order } else { sum }
    };
    // Select exponent increments instead of branching on the random
    // partition. The caller supplies equivalent ordinary-residue products.
    let partition = s[0] % 3;
    let square = partition == 1;
    let db = if square {
        s[1]
    } else {
        u64::from(partition == 2)
    };
    let da = if square {
        s[2]
    } else {
        u64::from(partition == 0)
    };
    s[0] = product(s[0], partition);
    s[1] = add(s[1], db);
    s[2] = add(s[2], da);
}

/// A bounded monotone stack detects repeated minima along the same walk.
/// Unlike Floyd's tortoise/hare, it advances only one orbit. A repeated
/// cycle minimum survives until its next occurrence. Cap storage and work;
/// the original Floyd walk remains available for every unsuccessful attempt.
fn rho_u64_stack<const CAPACITY: usize>(
    n: u64,
    order: u64,
    a: u64,
    b: u64,
    start: [u64; 3],
) -> Option<u64> {
    let modulus = WordModulus::new(n);
    assert!(CAPACITY > 0);
    let mut stack = [[0_u64; 3]; CAPACITY];
    stack[0] = start;
    let mut len = 1;
    let mut cursor = start;
    let factors = [modulus.fixed(a), modulus.fixed(b)];
    for _ in 0..order {
        rho_step_fixed(&mut cursor, modulus, order, &factors);
        while len > 0 && stack[len - 1][0] > cursor[0] {
            len -= 1;
        }
        if len > 0 && stack[len - 1][0] == cursor[0] {
            let checkpoint = stack[len - 1];
            let r = (checkpoint[2] as i128 - cursor[2] as i128).rem_euclid(order as i128);
            let inv = invert(&BigInt::from(r), &BigInt::from(order))?;
            let d = (cursor[1] as i128 - checkpoint[1] as i128).rem_euclid(order as i128);
            return (inv * BigInt::from(d))
                .mod_floor(&BigInt::from(order))
                .to_u64();
        }
        if len == stack.len() {
            return None;
        }
        stack[len] = cursor;
        len += 1;
    }
    None
}

/// Preserve every successful old retry on a stack cap, exhausted work budget,
/// noninvertible collision, or invalid candidate. Random starts stay identical.
fn rho_u64<const CAPACITY: usize>(
    n: u64,
    order: u64,
    a: u64,
    b: u64,
    start: [u64; 3],
) -> Option<u64> {
    let modulus = WordModulus::new(n);
    let valid = |e: &u64| modulus.pow(b, *e) == a;
    rho_u64_stack::<CAPACITY>(n, order, a, b, start)
        .filter(valid)
        .or_else(|| rho_u64_floyd(n, order, a, b, start).filter(valid))
}

fn rho_u64_floyd(n: u64, order: u64, a: u64, b: u64, start: [u64; 3]) -> Option<u64> {
    let modulus = WordModulus::new(n);
    let mut sa = start;
    let mut sb = start;
    rho_step_u64(&mut sb, modulus, order, a, b);
    for _ in 0..order {
        rho_step_u64(&mut sa, modulus, order, a, b);
        rho_step_u64(&mut sb, modulus, order, a, b);
        rho_step_u64(&mut sb, modulus, order, a, b);
        if sa[0] == sb[0] {
            let r = (sa[2] as i128 - sb[2] as i128).rem_euclid(order as i128);
            let inv = invert(&BigInt::from(r), &BigInt::from(order))?;
            let d = (sb[1] as i128 - sa[1] as i128).rem_euclid(order as i128);
            let e = (inv * BigInt::from(d)).mod_floor(&BigInt::from(order));
            return e.to_u64();
        }
    }
    None
}

fn rho_step(
    x: &mut BigInt,
    e_b: &mut BigInt,
    e_a: &mut BigInt,
    a: &BigInt,
    b: &BigInt,
    n: &BigInt,
    order: &BigInt,
) {
    match (&*x % 3u32).to_u32() {
        Some(0) => {
            *x = (a * &*x) % n;
            *e_a = (&*e_a + 1u32) % order;
        }
        Some(1) => {
            *x = (&*x * &*x) % n;
            *e_b = (&*e_b + &*e_b) % order;
            *e_a = (&*e_a + &*e_a) % order;
        }
        _ => {
            *x = (b * &*x) % n;
            *e_b = (&*e_b + 1u32) % order;
        }
    }
}

/// `_discrete_log_pollard_rho(n, a, b, order, retries, rseed)`.
pub fn discrete_log_pollard_rho(
    n: &BigInt,
    a: &BigInt,
    b: &BigInt,
    order: Option<&BigInt>,
    retries: u64,
    rseed: u64,
) -> NResult<BigInt> {
    discrete_log_rho(n, a, b, order, retries, rseed, false)
}

/// The adaptive solver knows its subgroup order is prime. Keep the explicit
/// low-level helper on the original detector: its seeded retry failures are
/// observable too, even when a different detector could find a valid answer.
fn discrete_log_rho(
    n: &BigInt,
    a: &BigInt,
    b: &BigInt,
    order: Option<&BigInt>,
    retries: u64,
    rseed: u64,
    use_stack: bool,
) -> NResult<BigInt> {
    let a = a.mod_floor(n);
    let b = b.mod_floor(n);
    let order = match order {
        Some(o) => o.clone(),
        None => n_order(&b, n)?,
    };
    let fail = || Err("Pollard's Rho failed to find logarithm".to_string());
    if order < big(2) {
        return fail();
    }
    let mut rng = PyRandom::from_u64(rseed);
    let top: BigInt = &order - 1;
    let fast = word(n).zip(word(&order));
    for _ in 0..retries {
        let mut aa = rng.randint(&BigInt::one(), &top);
        let mut ba = rng.randint(&BigInt::one(), &top);
        let mut xa = (b.pow_mod(&aa, n) * a.pow_mod(&ba, n)) % n;
        if let Some((nu, ou)) = fast {
            let w = |v: &BigInt| word(v).unwrap();
            let start = [w(&xa), w(&aa), w(&ba)];
            let candidate = if use_stack {
                rho_u64::<64>(nu, ou, w(&a), w(&b), start)
            } else {
                rho_u64_floyd(nu, ou, w(&a), w(&b), start)
            };
            match candidate {
                Some(e) => {
                    let e = BigInt::from(e);
                    if (b.pow_mod(&e, n) - &a).mod_floor(n).is_zero() {
                        return Ok(e);
                    }
                    continue;
                }
                None => continue,
            }
        }
        let (mut xb, mut ab, mut bb) = (xa.clone(), aa.clone(), ba.clone());
        rho_step(&mut xb, &mut ab, &mut bb, &a, &b, n, &order);
        let mut j = BigInt::zero();
        while j < order {
            rho_step(&mut xa, &mut aa, &mut ba, &a, &b, n, &order);
            rho_step(&mut xb, &mut ab, &mut bb, &a, &b, n, &order);
            rho_step(&mut xb, &mut ab, &mut bb, &a, &b, n, &order);
            if xa == xb {
                let r = (&ba - &bb).mod_floor(&order);
                if let Some(inv) = invert(&r, &order) {
                    let e = (inv * (&ab - &aa)).mod_floor(&order);
                    if (b.pow_mod(&e, n) - &a).mod_floor(n).is_zero() {
                        return Ok(e);
                    }
                }
                break;
            }
            j += 1;
        }
    }
    fail()
}

fn smooth_exponents(n: BigInt, fb: &[u64]) -> Option<Vec<BigInt>> {
    match n.to_u64() {
        Some(w) => smooth_exponents_u64(w, fb),
        None => smooth_exponents_big(n, fb),
    }
}

fn smooth_exponents_big(mut n: BigInt, fb: &[u64]) -> Option<Vec<BigInt>> {
    let mut out = vec![BigInt::zero(); fb.len()];
    for (i, &p) in fb.iter().enumerate() {
        let pb = BigInt::from(p);
        while (&n % &pb).is_zero() {
            out[i] += 1;
            n /= &pb;
        }
    }
    if n.is_one() { Some(out) } else { None }
}

/// `smooth_exponents` of a machine word: trial division without
/// allocating, stopping once the cofactor is 1.
fn smooth_exponents_u64(mut n: u64, fb: &[u64]) -> Option<Vec<BigInt>> {
    if n == 0 {
        return None;
    }
    let mut out = vec![0_u32; fb.len()];
    for (i, &p) in fb.iter().enumerate() {
        if n == 1 {
            break;
        }
        while n % p == 0 {
            out[i] += 1;
            n /= p;
        }
    }
    (n == 1).then(|| out.into_iter().map(BigInt::from).collect())
}

/// `_discrete_log_index_calculus(n, a, b, order, rseed)`.
pub fn discrete_log_index_calculus(
    n: &BigInt,
    a: &BigInt,
    b: &BigInt,
    order: &BigInt,
    rseed: u64,
) -> NResult<BigInt> {
    let failed = || Err("Index Calculus failed".to_string());
    let mut rng = PyRandom::from_u64(rseed);
    let a = a.mod_floor(n);
    let b = b.mod_floor(n);
    let ln_n = ln(n);
    let ll = ln_n.ln();
    let bb = (0.5 * (ln_n * ll).sqrt() * (1.0 + 1.0 / ll)).exp() as u64;
    let max = 5 * bb * bb;
    let fb = primes_in(2, bb);
    let lf = fb.len();
    let ordermo: BigInt = order - 1;
    let mut abx = a.clone();
    let mut relationa: Option<Vec<BigInt>> = None;
    let mut x = BigInt::zero();
    while x < *order {
        if abx.is_one() {
            return Ok((order - &x).mod_floor(order));
        }
        if let Some(r) = smooth_exponents(abx.clone(), &fb) {
            let mut r: Vec<BigInt> = r.into_iter().map(|v| v.mod_floor(order)).collect();
            r.push(x.clone());
            relationa = Some(r);
            break;
        }
        abx = (abx * &b) % n;
        x += 1;
    }
    let Some(mut relationa) = relationa else {
        return failed();
    };
    let mut relations: Vec<Option<Vec<BigInt>>> = vec![None; lf];
    let (mut k, mut kk) = (1usize, 0u64);
    while k < 3 * lf && kk < max {
        let x = rng.randint(&BigInt::one(), &ordermo);
        let Some(mut relation) = smooth_exponents(b.pow_mod(&x, n), &fb) else {
            kk += 1;
            continue;
        };
        k += 1;
        kk = 0;
        relation.push(x);
        let mut index = lf;
        for i in 0..lf {
            let ri = relation[i].mod_floor(order);
            if ri > BigInt::zero()
                && let Some(rel) = &relations[i]
            {
                for j in 0..=lf {
                    relation[j] = (&relation[j] - &ri * &rel[j]).mod_floor(order);
                }
            } else {
                relation[i] = ri;
            }
            if relation[i] > BigInt::zero() && index == lf {
                index = i;
            }
        }
        if index == lf || relations[index].is_some() {
            continue;
        }
        let rinv = invert(&relation[index], order).ok_or("not invertible")?;
        for r in relation.iter_mut().skip(index) {
            *r = (&rinv * &*r).mod_floor(order);
        }
        relations[index] = Some(relation);
        let mut all_zero = true;
        for i in 0..lf {
            if relationa[i] > BigInt::zero()
                && let Some(rel) = &relations[i]
            {
                let rbi = relationa[i].clone();
                for j in 0..=lf {
                    relationa[j] = (&relationa[j] - &rbi * &rel[j]).mod_floor(order);
                }
            }
            if relationa[i] > BigInt::zero() {
                all_zero = false;
                break;
            }
        }
        if all_zero {
            let x = (order - &relationa[lf]).mod_floor(order);
            if b.pow_mod(&x, n) == a {
                return Ok(x);
            }
            return failed();
        }
    }
    failed()
}

/// `_discrete_log_pohlig_hellman(n, a, b, order, order_factors)`.
pub fn discrete_log_pohlig_hellman(
    n: &BigInt,
    a: &BigInt,
    b: &BigInt,
    order: Option<&BigInt>,
    order_factors: Option<&[(BigInt, u64)]>,
) -> NResult<BigInt> {
    let a = a.mod_floor(n);
    let b = b.mod_floor(n);
    let order = match order {
        Some(o) => o.clone(),
        None => n_order(&b, n)?,
    };
    let fs: Vec<(BigInt, u64)> = match order_factors {
        Some(f) => f.to_vec(),
        None => factorint(&order)
            .into_iter()
            .map(|(p, e)| (p, e as u64))
            .collect(),
    };
    let mut l = vec![BigInt::zero(); fs.len()];
    for (i, (pi, ri)) in fs.iter().enumerate() {
        for j in 0..*ri {
            let binv = pow_mod(&b, &-&l[i], n).ok_or("not invertible")?;
            let pj1 = num_traits::pow(pi.clone(), j as usize + 1);
            let aj = ((&a * binv) % n).pow_mod(&(&order / pj1), n);
            let bj = b.pow_mod(&(&order / pi), n);
            let cj = discrete_log_with(n, &aj, &bj, Some(pi), Some(true), None)?;
            l[i] += cj * num_traits::pow(pi.clone(), j as usize);
        }
    }
    let ms: Vec<BigInt> = fs
        .iter()
        .map(|(p, e)| num_traits::pow(p.clone(), *e as usize))
        .collect();
    Ok(crt(&ms, &l).map(|r| r.0).unwrap_or_default())
}

/// [`discrete_log`] for a base that has a factor in common with `n`. With
/// `n = m*s`, where `m` has no factor in common with `b` and `s` divides
/// `b**k`, an exponent from `k` on needs only `s | a` and the logarithm modulo
/// `m`; the few below `k` are tried.
fn discrete_log_common_factor(n: &BigInt, a: &BigInt, b: &BigInt) -> NResult<BigInt> {
    let (a, b) = (a.mod_floor(n), b.mod_floor(n));
    let mut m = n.clone();
    loop {
        let common = b.gcd(&m);
        if common.is_one() {
            break;
        }
        m /= common;
    }
    let s = n / &m;
    let mut k = BigInt::zero();
    let mut power = BigInt::one();
    while !(&power % &s).is_zero() {
        if power == a {
            return Ok(k);
        }
        power = (power * &b) % n;
        k += 1;
    }
    if !(&a % &s).is_zero() {
        return Err(NO_LOG.into());
    }
    let inverse = invert(&(&power % &m), &m).ok_or(NO_LOG)?;
    let rest = discrete_log(&m, &((a * inverse) % &m), &(b % &m), None)?;
    Ok(k + rest)
}

/// `discrete_log(n, a, b, order, prime_order)`: the least `x >= 0` with
/// `b**x = a (mod n)`.
pub fn discrete_log(n: &BigInt, a: &BigInt, b: &BigInt, order: Option<&BigInt>) -> NResult<BigInt> {
    discrete_log_with(n, a, b, order, None, None)
}

fn discrete_log_with(
    n: &BigInt,
    a: &BigInt,
    b: &BigInt,
    order: Option<&BigInt>,
    prime_order: Option<bool>,
    _seed: Option<u64>,
) -> NResult<BigInt> {
    if *n < BigInt::one() {
        return Err("n should be positive".into());
    }
    if n.is_one() {
        return Ok(BigInt::zero());
    }
    if order.is_none() && !b.gcd(n).is_one() {
        return discrete_log_common_factor(n, a, b);
    }
    let mut order_factors: Option<Vec<(BigInt, u64)>> = None;
    let order = match order {
        Some(o) => o.clone(),
        None => {
            let mut factors: Vec<(BigInt, u64)> = vec![];
            let bump = |p: BigInt, k: u64, fs: &mut Vec<(BigInt, u64)>| match fs
                .iter_mut()
                .find(|e| e.0 == p)
            {
                Some(e) => e.1 += k,
                None => fs.push((p, k)),
            };
            for (px, kx) in factorint(n) {
                if kx > 1 {
                    bump(px.clone(), kx as u64 - 1, &mut factors);
                }
                for (py, ky) in factorint(&(&px - 1)) {
                    bump(py, ky as u64, &mut factors);
                }
            }
            let mut order = BigInt::one();
            for (px, kx) in &factors {
                order *= num_traits::pow(px.clone(), *kx as usize);
            }
            let mut ofs = vec![];
            for (p, e) in &factors {
                let mut i = 0;
                for _ in 0..*e {
                    if b.mod_floor(n).pow_mod(&(&order / p), n).is_one() {
                        order /= p;
                        i += 1;
                    } else {
                        break;
                    }
                }
                if i < *e {
                    ofs.push((p.clone(), e - i));
                }
            }
            order_factors = Some(ofs);
            order
        }
    };
    let prime_order = prime_order.unwrap_or_else(|| isprime(&order));
    if order < big(1000) {
        return discrete_log_trial_mul(n, a, b, Some(&order));
    }
    if prime_order {
        let ln_n = ln(n);
        if 4.0 * (ln_n * ln_n.ln()).sqrt() < ln(&order) - 10.0 {
            return discrete_log_index_calculus(n, a, b, &order, 0);
        }
        if order < big(1_000_000_000_000) {
            return discrete_log_shanks_steps(n, a, b, Some(&order));
        }
        return discrete_log_rho(n, a, b, Some(&order), 10, 0, true);
    }
    discrete_log_pohlig_hellman(n, a, b, Some(&order), order_factors.as_deref())
}

#[cfg(test)]
#[path = "dlog/word_walk_tests.rs"]
mod word_walk_tests;
