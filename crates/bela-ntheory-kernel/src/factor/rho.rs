//! Pollard's rho and `p - 1` methods, drawing their retries from Python's
//! random generator as SymPy does.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Zero as _};

use crate::NResult;
use crate::rng::PyRandom;
use crate::util::PowMod as _;
use crate::util::big;

/// Steps of `pollard_rho` between gcds.
const RHO_BATCH: u32 = 64;

/// `pollard_rho(n, s, a, retries, seed, max_steps)` with the default
/// `F(x) = x**2 + a`.
pub fn pollard_rho(
    n: &BigInt,
    s: &BigInt,
    a: &BigInt,
    retries: u64,
    seed: &BigInt,
    max_steps: Option<u64>,
) -> NResult<Option<BigInt>> {
    if *n < big(5) {
        return Err("pollard_rho should receive n > 4".into());
    }
    let mut rng = PyRandom::new(&(seed + retries));
    let mut v = s.clone();
    let mut a = a.clone();
    for _ in 0..=retries {
        let mut u = v.clone();
        let f = |x: &BigInt, a: &BigInt| (x * x + a).mod_floor(n);
        let mut j = 0u64;
        let over = |j: u64| max_steps.is_some_and(|ms| ms > 0 && j > ms);
        loop {
            // A batch of steps with one gcd of the product of the
            // differences: it is 1 exactly when every step's gcd is 1.
            let (u0, v0) = (u.clone(), v.clone());
            let mut q = BigInt::one();
            let mut steps = 0;
            while steps < RHO_BATCH && !over(j) && !q.is_zero() {
                j += 1;
                u = f(&u, &a);
                v = f(&f(&v, &a), &a);
                q = (q * (&u - &v)).mod_floor(n);
                steps += 1;
            }
            if q.gcd(n).is_one() {
                if over(j) {
                    break;
                }
                continue;
            }
            // Replay the batch step by step to stop where SymPy does.
            (u, v) = (u0, v0);
            let mut found = None;
            for _ in 0..steps {
                u = f(&u, &a);
                v = f(&f(&v, &a), &a);
                let g = (&u - &v).gcd(n);
                if !g.is_one() {
                    found = Some(g);
                    break;
                }
            }
            let g = found.expect("a step of the batch shares a factor with n");
            if g == *n {
                break;
            }
            return Ok(Some(g));
        }
        v = rng.randint(&big(0), &(n - 1));
        a = rng.randint(&big(1), &(n - 3));
    }
    Ok(None)
}

/// `pollard_pm1(n, B, a, retries, seed)`.
pub fn pollard_pm1(
    n: &BigInt,
    b: u64,
    a: &BigInt,
    retries: u64,
    seed: &BigInt,
) -> NResult<Option<BigInt>> {
    if *n < big(4) || b < 3 {
        return Err("pollard_pm1 should receive n > 3 and B > 2".into());
    }
    let mut rng = PyRandom::new(&(seed + b));
    let mut a = a.clone();
    // `sieve.primerange(2, B + 1)`: the shared sieve grows.
    let primes = crate::generate::global::sieve_primes(2, b + 1);
    for _ in 0..=retries {
        let mut am = a.clone();
        for &p in &primes {
            // int(math.log(B, p)), with the float rounding.
            let e = ((b as f64).ln() / (p as f64).ln()) as u32;
            am = am.pow_mod(&num_traits::pow(BigInt::from(p), e as usize), n);
        }
        let g = (&am - 1u32).gcd(n);
        if big(1) < g && g < *n {
            return Ok(Some(g));
        }
        a = rng.randint(&big(2), &(n - 2));
    }
    Ok(None)
}
