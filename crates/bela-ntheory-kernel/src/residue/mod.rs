//! `sympy.ntheory.residue_ntheory`: orders, primitive roots, power
//! residues, modular roots, discrete logarithms and congruences.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::NResult;
use crate::factor::{factorint, perfect_power_max};
use crate::primetest::{isprime, jacobi};
use crate::util::{big, bit_scan1, modpow, remove};

mod binomial;
mod congruence;
mod dlog;
mod nthroot;
mod primitive_iter;
mod sqrt;
mod sqrt_iter;

pub use primitive_iter::{PrimitiveRootIter, PrimitiveRootValue};

pub use binomial::{binomial_mod, binomial_mod_prime_power};
pub use congruence::{csolve, linear_congruence, quadratic_congruence};
pub use dlog::{
    discrete_log, discrete_log_index_calculus, discrete_log_pohlig_hellman,
    discrete_log_pollard_rho, discrete_log_shanks_steps, discrete_log_trial_mul,
};
pub use nthroot::{is_nthpow_residue, nthroot_mod, nthroot_mod_prime_power};
pub use sqrt::{SqrtPart, sqrt_mod_parts, sqrt_mod_prime_power};
pub use sqrt_iter::{sqrt_mod, sqrt_mod_iter};

/// `jacobi_symbol(m, n)` for odd positive `n`.
pub fn jacobi_symbol(m: &BigInt, n: &BigInt) -> NResult<i32> {
    if n.is_negative() || n.is_even() {
        return Err("n should be an odd positive integer".into());
    }
    Ok(jacobi(m, n))
}

/// `legendre_symbol(a, p)` for an odd prime `p`.
pub fn legendre_symbol(a: &BigInt, p: &BigInt) -> NResult<i32> {
    if !isprime(p) || *p == big(2) {
        return Err("p should be an odd prime".into());
    }
    Ok(jacobi(a, p))
}

/// `n_order(a, n)`: the multiplicative order of `a` modulo `n`.
pub fn n_order(a: &BigInt, n: &BigInt) -> NResult<BigInt> {
    if *n <= BigInt::one() {
        return Err("n should be an integer greater than 1".into());
    }
    let a = a.mod_floor(n);
    if a.is_one() {
        return Ok(BigInt::one());
    }
    if !a.gcd(n).is_one() {
        return Err("The two numbers should be relatively prime".into());
    }
    let mut a_order = BigInt::one();
    for (p, e) in factorint(n) {
        let pe = num_traits::pow(p.clone(), e as usize);
        let pe_order: BigInt = (&p - 1) * num_traits::pow(p.clone(), e as usize - 1);
        let mut fs: Vec<(BigInt, u32)> = factorint(&(&p - 1));
        if e > 1 {
            fs.push((p.clone(), e - 1));
        }
        let mut order = BigInt::one();
        for (px, ex) in fs {
            let mut x = modpow(
                &a,
                &(&pe_order / num_traits::pow(px.clone(), ex as usize)),
                &pe,
            );
            while !x.is_one() {
                x = modpow(&x, &px, &pe);
                order *= &px;
            }
        }
        a_order = a_order.lcm(&order);
    }
    Ok(a_order)
}

thread_local! {
    static PRIMITIVE_ROOTS: std::cell::RefCell<Vec<(BigInt, BigInt)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Empty this thread's retained primitive roots.
pub fn clear_primitive_root_memo() {
    PRIMITIVE_ROOTS.with_borrow_mut(Vec::clear);
}

/// The least primitive root of the odd prime `p` (or 2 for 3).
fn least_primitive_root_prime(p: &BigInt) -> BigInt {
    if *p == big(3) {
        return big(2);
    }
    let r8 = (p % 8u32).to_u32().unwrap_or(0);
    let g_min = if r8 == 1 || r8 == 7 { 3 } else { 2 };
    if *p < big(41) {
        return big(if *p == big(23) { 5 } else { g_min });
    }
    // The decomposition of p-1 dominates repeated primitive-root queries.
    // Never bypass a caller's factor-cache callbacks; the native-only memo
    // holds public moduli and their roots, not exponents or random state.
    let cacheable = p.bits() <= 256 && !crate::factor::scoped_hooks_installed();
    if cacheable
        && let Some(root) = PRIMITIVE_ROOTS.with_borrow(|roots| {
            roots
                .iter()
                .find(|(key, _)| key == p)
                .map(|(_, root)| root.clone())
        })
    {
        return root;
    }
    let pm1: BigInt = p - 1;
    let v: Vec<BigInt> = factorint(&pm1).into_iter().map(|(q, _)| &pm1 / q).collect();
    let mut g = big(g_min);
    while g < *p {
        if v.iter().all(|pw| !modpow(&g, pw, p).is_one()) {
            if cacheable {
                PRIMITIVE_ROOTS.with_borrow_mut(|roots| {
                    if roots.len() == 16 {
                        roots.remove(0);
                    }
                    roots.push((p.clone(), g.clone()));
                });
            }
            return g;
        }
        g += 1;
    }
    g
}

pub(crate) fn primitive_root_prime_iter_first(p: &BigInt) -> BigInt {
    least_primitive_root_prime(p)
}

/// The primitive roots of the odd prime p, least first.
pub fn primitive_root_prime_iter(p: &BigInt) -> Vec<BigInt> {
    PrimitiveRootIter::new(p.clone(), 1, false)
        .map(PrimitiveRootValue::into_bigint)
        .collect()
}

/// The primitive roots of p**e, in lift order.
pub fn primitive_root_prime_power_iter(p: &BigInt, e: u32) -> Vec<BigInt> {
    PrimitiveRootIter::new(p.clone(), e, false)
        .map(PrimitiveRootValue::into_bigint)
        .collect()
}

/// The primitive roots of 2*p**e, in lift order.
pub fn primitive_root_prime_power2_iter(p: &BigInt, e: u32) -> Vec<BigInt> {
    PrimitiveRootIter::new(p.clone(), e, true)
        .map(PrimitiveRootValue::into_bigint)
        .collect()
}

/// The modulus `p` as `(q, e, even)` with `p = q**e` or `2*q**e` for an
/// odd prime `q`, or None when there is no primitive root.
fn cyclic_parts(p: &BigInt) -> Option<(BigInt, u32, bool)> {
    let even = p.is_even();
    let q = if !even {
        p.clone()
    } else if !(p % 4u32).is_zero() {
        p / 2
    } else {
        return None;
    };
    if isprime(&q) {
        return Some((q, 1, even));
    }
    let (q, e) = perfect_power_max(&q, 3)?;
    if !isprime(&q) {
        return None;
    }
    Some((q, e as u32, even))
}

/// `primitive_root(p, smallest)`: a primitive root modulo `p`, or None.
pub fn primitive_root_opt(p: &BigInt, smallest: bool) -> NResult<Option<BigInt>> {
    primitive_root_with(p, || Ok(smallest), std::convert::identity)
}

/// Read the caller's `smallest` policy only when a search is needed.
/// A language adapter can then preserve short-circuiting of truth tests.
pub fn primitive_root_with<E>(
    p: &BigInt,
    smallest: impl FnOnce() -> Result<bool, E>,
    error: impl Fn(String) -> E,
) -> Result<Option<BigInt>, E> {
    if *p <= BigInt::one() {
        return Err(error("p should be an integer greater than 1".into()));
    }
    if *p <= big(4) {
        return Ok(Some(p - 1));
    }
    let Some((q, e, even)) = cyclic_parts(p) else {
        return Ok(None);
    };
    if !smallest()? {
        // The first value of the iterators.
        let g = least_primitive_root_prime(&q);
        if e == 1 {
            return Ok(Some(if even && g.is_even() { g + &q } else { g }));
        }
        let q2: BigInt = &q * &q;
        let ginv = crate::util::pow_mod(&g, &(2 - &q), &q2).unwrap_or_default();
        let t = (&g - ginv).mod_floor(&q2);
        let first = if t.is_zero() { &g + &q } else { g };
        let pe = num_traits::pow(q.clone(), e as usize);
        return Ok(Some(if even && first.is_even() {
            first + pe
        } else {
            first
        }));
    }
    if even {
        let mut i = big(3);
        while i < *p {
            if !(&i % &q).is_zero() && is_primitive_root(&i, p).map_err(&error)? {
                return Ok(Some(i));
            }
            i += 2;
        }
    }
    let g = least_primitive_root_prime(&q);
    if e == 1 || !modpow(&g, &(&q - 1), &(&q * &q)).is_one() {
        return Ok(Some(g));
    }
    let mut i: BigInt = &g + 1;
    while i < *p {
        if !(&i % &q).is_zero() && is_primitive_root(&i, p).map_err(&error)? {
            return Ok(Some(i));
        }
        i += 1;
    }
    Ok(None)
}

/// `primitive_root(p)`: the smallest primitive root modulo `p`, if any.
pub fn primitive_root(p: &BigInt) -> NResult<Option<BigInt>> {
    primitive_root_opt(p, true)
}

/// `is_primitive_root(a, p)`.
pub fn is_primitive_root(a: &BigInt, p: &BigInt) -> NResult<bool> {
    if *p <= BigInt::one() {
        return Err("p should be an integer greater than 1".into());
    }
    let a = a.mod_floor(p);
    if !a.gcd(p).is_one() {
        return Err("The two numbers should be relatively prime".into());
    }
    if *p <= big(4) {
        return Ok(a == p - 1);
    }
    let Some((q, e, _)) = cyclic_parts(p) else {
        return Ok(false);
    };
    let qm1: BigInt = &q - 1;
    let mut primes: Vec<BigInt> = factorint(&qm1).into_iter().map(|(r, _)| r).collect();
    let order = if e == 1 {
        qm1
    } else {
        primes.push(q.clone());
        num_traits::pow(q.clone(), e as usize - 1) * qm1
    };
    Ok(primes
        .iter()
        .all(|r| !modpow(&a, &(&order / r), p).is_one()))
}

/// `is_quad_residue(a, p)`.
pub fn is_quad_residue(a: &BigInt, p: &BigInt) -> NResult<bool> {
    if *p < BigInt::one() {
        return Err("p must be > 0".into());
    }
    let mut p = p.clone();
    let mut a = a.mod_floor(&p);
    if a < big(2) || p < big(3) {
        return Ok(true);
    }
    let t = bit_scan1(&p);
    if t > 0 {
        let a_: BigInt = &a % (BigInt::one() << t);
        if !a_.is_zero() {
            let r = bit_scan1(&a_);
            if r % 2 == 1 || !((&a_ >> r) & big(6)).is_zero() {
                return Ok(false);
            }
        }
        p >>= t;
        a %= &p;
        if a < big(2) || p < big(3) {
            return Ok(true);
        }
    }
    let j = jacobi(&a, &p);
    if j == -1 || isprime(&p) {
        return Ok(j == 1);
    }
    for (px, ex) in factorint(&p) {
        if !(&a % &px).is_zero() {
            if jacobi(&a, &px) != 1 {
                return Ok(false);
            }
        } else {
            let a_ = &a % num_traits::pow(px.clone(), ex as usize);
            if a_.is_zero() {
                continue;
            }
            let (a_, r) = remove(&a_, &px);
            if r % 2 == 1 || jacobi(&a_, &px) != 1 {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// `quadratic_residues(p)`.
pub fn quadratic_residues(p: &BigInt) -> NResult<Vec<BigInt>> {
    if p.is_zero() {
        return Err("pow() 3rd argument cannot be 0".into());
    }
    let mut r: Vec<BigInt> = vec![];
    let half = p.div_floor(&BigInt::from(2));
    let mut i = BigInt::zero();
    while i <= half {
        r.push((&i * &i).mod_floor(p));
        i += 1;
    }
    r.sort();
    r.dedup();
    Ok(r)
}

#[cfg(test)]
mod quadratic_residue_tests;

#[cfg(test)]
mod primitive_root_memo_tests;
