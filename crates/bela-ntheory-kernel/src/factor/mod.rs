//! `sympy.ntheory.factor_`: `factorint` and the functions built on it.
//!
//! `factorint` follows SymPy's strategy step for step through the cheap
//! stages (trial division, Fermat's method for close factors, rounds of
//! trial division, Pollard `p - 1` and rho) so that its verbose trace, its
//! use of `factor_cache` and its `limit` behavior match. A composite
//! cofactor that survives them goes to elliptic curves and the quadratic
//! sieve, whose cost depends on the cofactor's size alone. The cache and
//! the trace go through [`Hooks`], which the Python layer implements.

use num_bigint::BigInt;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::ecm::ecm_one_factor_checked;
use crate::primetest::isprime;
use crate::util::{big, isqrt, remove, sqrtrem};

mod divisors;
#[cfg(test)]
mod fermat_tests;
mod hooks;
mod misc;
mod power;
mod power_rational;
pub mod quadratic_sieve;
mod rho;
#[cfg(test)]
mod sieve_tests;
mod small;

pub use divisors::{
    Divisors, antidivisor_count, antidivisors, core, divisor_count, divisor_sigma, divisor_sigma_k,
    divisors, divisors_unsorted, udivisor_count, udivisors,
};
pub use hooks::{Hooks, NoHooks, scoped_hooks_installed, with_hooks};
pub use misc::{
    abundance, dra, drm, is_abundant, is_amicable, is_deficient, is_perfect,
    multiplicity_in_factorial, smoothness,
};
pub use power::{allows_root, may_be_power, perfect_power, perfect_power_max};
pub use power_rational::{Ratio, perfect_power_rational};
pub use rho::{pollard_pm1, pollard_rho};

/// An insertion-ordered `{factor: exponent}` (a Python dict).
#[derive(Clone, Debug, Default)]
pub struct Factors(pub Vec<(BigInt, u64)>);

impl Factors {
    pub fn set(&mut self, k: BigInt, v: u64) {
        match self.0.iter_mut().find(|(p, _)| *p == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k, v)),
        }
    }
    pub fn add(&mut self, k: BigInt, v: u64) {
        match self.0.iter_mut().find(|(p, _)| *p == k) {
            Some(e) => e.1 += v,
            None => self.0.push((k, v)),
        }
    }
    pub fn get(&self, k: &BigInt) -> Option<u64> {
        self.0.iter().find(|(p, _)| p == k).map(|e| e.1)
    }
    pub fn keys(&self) -> Vec<BigInt> {
        self.0.iter().map(|e| e.0.clone()).collect()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The most bits of a number that trial division up to a limit tests for a
/// prime.
const TESTED_BITS: u64 = 2048;

/// `factorint`'s options.
#[derive(Clone, Debug)]
pub struct Opts {
    pub limit: Option<BigInt>,
    pub use_trial: bool,
    pub use_rho: bool,
    pub use_pm1: bool,
    pub use_ecm: bool,
    pub verbose: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts {
            limit: None,
            use_trial: true,
            use_rho: true,
            use_pm1: true,
            use_ecm: true,
            verbose: false,
        }
    }
}

pub(crate) fn factor_msg(k: &BigInt, e: u64) -> String {
    format!("\t{k} ** {e}")
}

const COMPLETE: &str = "Factorization is complete.";

/// `factorint(n)` with the default options: `[(p, e)]` with ascending
/// primes; `-1` comes last for a negative `n` and `0` factors as
/// `[(0, 1)]`.
pub fn factorint(n: &BigInt) -> Vec<(BigInt, u32)> {
    let f = hooks::scoped(|h| factorint_with(n, &Opts::default(), h));
    let mut v: Vec<(BigInt, u32)> = f.0.into_iter().map(|(p, e)| (p, e as u32)).collect();
    let neg = v.iter().position(|(p, _)| *p == big(-1));
    let m1 = neg.map(|i| v.remove(i));
    v.sort();
    v.extend(m1);
    v
}

/// `factorint` for machine-size `n`.
pub fn factorint_u64(n: u64) -> Vec<(u64, u32)> {
    factorint(&BigInt::from(n))
        .into_iter()
        .map(|(p, e)| (p.to_u64().expect("small"), e))
        .collect()
}

/// `primefactors(n)`: the distinct primes dividing `n`, ascending.
pub fn primefactors(n: &BigInt) -> Vec<BigInt> {
    factorint(n)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| *p > BigInt::one())
        .collect()
}

/// `totient(n)` for `n >= 1`.
pub fn totient(n: &BigInt) -> BigInt {
    totient_from_factors(&factorint(n))
}

/// Euler's totient of `prod(p**e)` from its factorization.
pub fn totient_from_factors(factors: &[(BigInt, u32)]) -> BigInt {
    let mut t = BigInt::one();
    for (p, e) in factors {
        t *= num_traits::pow(p.clone(), *e as usize - 1) * (p - 1);
    }
    t
}

/// `reduced_totient(n)` (Carmichael's function) for `n >= 1`.
pub fn reduced_totient(n: &BigInt) -> BigInt {
    reduced_totient_from_factors(&factorint(n))
}

/// Carmichael's function of `prod(p**e)` from its factorization.
pub fn reduced_totient_from_factors(factors: &[(BigInt, u32)]) -> BigInt {
    use num_integer::Integer as _;
    let mut t = BigInt::one();
    for (p, e) in factors {
        let phi: BigInt = if *p == big(2) && *e > 2 {
            BigInt::one() << (e - 2)
        } else {
            num_traits::pow(p.clone(), *e as usize - 1) * (p - 1)
        };
        t = t.lcm(&phi);
    }
    t
}

/// `mobius(n)` for `n >= 1`.
pub fn mobius(n: &BigInt) -> i32 {
    let fs = factorint(n);
    if fs.iter().any(|(_, e)| *e > 1) {
        0
    } else if fs.len() % 2 == 0 {
        1
    } else {
        -1
    }
}

/// `primenu(n)`: the number of distinct prime factors.
pub fn primenu(n: &BigInt) -> usize {
    factorint(n).len()
}

/// `primeomega(n)`: the number of prime factors with multiplicity.
pub fn primeomega(n: &BigInt) -> u64 {
    factorint(n).iter().map(|(_, e)| *e as u64).sum()
}

/// `multiplicity(p, n)` for integers: the largest `m` with `p**m | n`;
/// `None` for `n == 0`.
pub fn multiplicity(p: &BigInt, n: &BigInt) -> crate::NResult<Option<u64>> {
    if n.is_zero() {
        return Ok(None);
    }
    let p = p.abs();
    if p < big(2) {
        return Err(format!("p must be an integer, 2 or larger, but got {p}"));
    }
    Ok(Some(remove(&n.abs(), &p).1))
}

/// `factorint(n, limit, use_trial, use_rho, use_pm1, use_ecm, verbose)`
/// for an integer `n`.
pub fn factorint_with(n: &BigInt, o: &Opts, h: &mut dyn Hooks) -> Factors {
    let mut o = o.clone();
    if let Some(l) = &o.limit {
        if l.is_zero() {
            o.limit = None;
        } else {
            o.use_ecm = false;
        }
    }
    if n.is_negative() {
        let sub = Opts {
            use_ecm: true,
            ..o.clone()
        };
        let mut f = factorint_with(&-n, &sub, h);
        f.set(big(-1), 1);
        return f;
    }
    if let Some(l) = &o.limit
        && *l < big(2)
    {
        let mut f = Factors::default();
        if !n.is_one() {
            f.set(n.clone(), 1);
        }
        return f;
    }
    if *n < big(10) {
        let small: [&[(i64, u64)]; 10] = [
            &[(0, 1)],
            &[],
            &[(2, 1)],
            &[(3, 1)],
            &[(2, 2)],
            &[(5, 1)],
            &[(2, 1), (3, 1)],
            &[(7, 1)],
            &[(2, 3)],
            &[(3, 2)],
        ];
        let i = n.to_usize().expect("small");
        return Factors(small[i].iter().map(|&(p, e)| (big(p), e)).collect());
    }
    Driver {
        o,
        h,
        escalating: (10_000, 50),
    }
    .run(n.clone())
}

struct Driver<'a> {
    o: Opts,
    h: &'a mut dyn Hooks,
    /// The bounds of the next curves once every other method is spent.
    escalating: (u64, u64),
}

/// The curves to run before the sieve, as `(B1, count)` pairs taken from the
/// end. Below about 55 digits the sieve costs less than the curves that
/// would find the smaller factor, so it runs first; above that a short
/// search for a factor of about a third of the digits pays for itself, and
/// it grows with the cofactor.
fn ecm_effort(n: &BigInt) -> Vec<(u64, u64)> {
    match n.to_string().len() {
        0..=55 => vec![],
        56..=65 => vec![(2_000, 20)],
        66..=75 => vec![(11_000, 40), (2_000, 25)],
        _ => vec![(50_000, 70), (11_000, 40), (2_000, 25)],
    }
}

impl Driver<'_> {
    fn say(&mut self, s: impl Into<String>) {
        if self.o.verbose {
            self.h.print(s.into());
        }
    }

    fn sub(&mut self, n: &BigInt, use_ecm: bool, verbose: bool) -> Factors {
        let o = Opts {
            use_ecm,
            verbose,
            ..self.o.clone()
        };
        factorint_with(n, &o, self.h)
    }

    fn run(mut self, mut n: BigInt) -> Factors {
        let mut factors = Factors::default();
        if self.o.verbose {
            let sn = n.to_string();
            if sn.len() > 50 {
                self.say(format!(
                    "Factoring {}..({} other digits)..{}",
                    &sn[..5],
                    sn.len() - 10,
                    &sn[sn.len() - 5..]
                ));
            } else {
                self.say(format!("Factoring {sn}"));
            }
        }
        let mut small = 1u64 << 15;
        let fail_max = 600;
        if let Some(l) = &self.o.limit {
            small = small.min(l.to_u64().unwrap_or(u64::MAX));
        }
        self.say(format!(
            "Trial division with ints [2 ... {small}] and fail_max={fail_max}"
        ));
        let (m, next_p) = small::factorint_small(&mut factors, n, small, fail_max, 2);
        n = m;
        if !factors.is_empty() && self.o.verbose {
            let mut ks = factors.0.clone();
            ks.sort();
            for (k, e) in ks {
                self.say(factor_msg(&k, e));
            }
        }
        if next_p == 0 {
            if n > BigInt::one() {
                factors.set(n, 1);
            }
            self.say(COMPLETE);
            return factors;
        }
        let mut next_p = BigInt::from(next_p);
        while let Some(p) = self.h.cache_get(&n) {
            let (q, e) = remove(&n, &p);
            n = q;
            factors.set(p, e);
        }
        if let Some(l) = self.o.limit.clone()
            && next_p > l
        {
            self.say(format!("Exceeded limit: {l}"));
            if self.check_termination(&mut factors, &n, &next_p) {
                return factors;
            }
            if n > BigInt::one() {
                factors.set(n, 1);
            }
            return factors;
        }
        if self.check_termination(&mut factors, &n, &next_p) {
            return factors;
        }
        // Fermat's method, for factors close to sqrt(n).
        let sqrt_n = isqrt(&n);
        let mut a: BigInt = &sqrt_n + 1;
        let n_mod4_is_1 = (&n % 4u32).is_one();
        if n_mod4_is_1 ^ a.bit(0) {
            a += 1;
        }
        let mut b2: BigInt = &a * &a - &n;
        for _ in 0..3 {
            let (b, rem) = sqrtrem(&b2);
            if rem.is_zero() {
                self.say("Close factors satisfying Fermat condition found.");
                for r in [&a - &b, &a + &b] {
                    let facs = self.sub(&r, true, self.o.verbose);
                    for (k, v) in &facs.0 {
                        factors.add(k.clone(), *v);
                    }
                    // #28624: a limited recursive factorization can retain
                    // composite residuals. Only certified prime discoveries
                    // may populate the prime-factor cache.
                }
                self.say(COMPLETE);
                return factors;
            }
            b2 += (&a + 1) << 2;
            a += 2;
        }
        let mut low = next_p.clone();
        let mut high: BigInt = &next_p * 2;
        let limit = match &self.o.limit {
            Some(l) => l.clone(),
            None => sqrt_n.clone(),
        } + 1;
        let mut iteration = 0;
        loop {
            if !self.h.keep_going() {
                return factors;
            }
            let high_ = (&high).min(&limit).clone();
            let mut found_trial = false;
            if self.o.use_trial {
                self.say(format!("Trial division with primes [{low} ... {high_}]"));
                let ps: Vec<BigInt> = prime_range(&low, &high_);
                let (m, found) = small::trial(&mut factors, n, &ps, self.o.verbose, self.h);
                n = m;
                found_trial = found;
                next_p = high_.clone();
                if found_trial && self.check_termination(&mut factors, &n, &next_p) {
                    return factors;
                }
            }
            if high > limit {
                self.say(format!("Exceeded limit: {limit}"));
                if n > BigInt::one() {
                    factors.set(n, 1);
                }
                self.say(COMPLETE);
                return factors;
            }
            if !found_trial {
                if self.o.use_pm1 {
                    self.say(format!(
                        "Pollard's p-1 with smoothness bound {low} and seed {high_}"
                    ));
                    let b = low.to_u64().unwrap_or(u64::MAX);
                    if let Ok(Some(c)) = pollard_pm1(&n, b, &big(2), 0, &high_)
                        && let Some(m) = self.split(&mut factors, n.clone(), c, &next_p)
                    {
                        n = m;
                        if self.check_termination(&mut factors, &n, &next_p) {
                            return factors;
                        }
                    }
                }
                if self.o.use_rho {
                    self.say(format!(
                        "Pollard's rho with retries 1, max_steps {low} and seed {high_}"
                    ));
                    let steps = low.to_u64();
                    if let Ok(Some(c)) = pollard_rho(&n, &big(2), &big(1), 1, &high_, steps)
                        && let Some(m) = self.split(&mut factors, n.clone(), c, &next_p)
                    {
                        n = m;
                        if self.check_termination(&mut factors, &n, &next_p) {
                            return factors;
                        }
                    }
                }
            }
            iteration += 1;
            if self.o.use_ecm && iteration >= 3 && n.to_string().len() >= 24 {
                break;
            }
            low = high.clone();
            high = &high * 2;
        }
        self.large_cofactor(factors, n, &next_p)
    }

    /// A composite cofactor past the reach of trial division, `p - 1` and
    /// rho: elliptic curves with an effort scaled to its size, then the
    /// quadratic sieve. A cofactor the sieve does not take (past
    /// [`quadratic_sieve::MAXIMUM_BITS`]) keeps going with curves of
    /// growing bounds, as it did before the sieve was there.
    fn large_cofactor(&mut self, mut factors: Factors, mut n: BigInt, next_p: &BigInt) -> Factors {
        let mut curves = ecm_effort(&n);
        let mut sieved = false;
        loop {
            if !self.h.keep_going() {
                return factors;
            }
            if let Some((b1, num_curves)) = curves.pop() {
                let b2 = 100 * b1;
                self.say(format!(
                    "Elliptic Curve with B1 bound {b1}, B2 bound {b2}, num_curves {num_curves}"
                ));
                let found = {
                    let hooks = &mut *self.h;
                    ecm_one_factor_checked(&n, b1, b2, num_curves, &BigInt::from(b1), &mut || {
                        hooks.keep_going()
                    })
                };
                if let Some(f) = found
                    && let Some(m) = self.split(&mut factors, n.clone(), f, next_p)
                {
                    n = m;
                    if self.check_termination(&mut factors, &n, next_p) {
                        return factors;
                    }
                    curves = ecm_effort(&n);
                    sieved = false;
                }
                continue;
            }
            if !sieved && n.bits() <= quadratic_sieve::MAXIMUM_BITS {
                sieved = true;
                self.say(format!("Quadratic sieve on {} digits", n.to_string().len()));
                let outcome = {
                    let hooks = &mut *self.h;
                    quadratic_sieve::factor(&n, &mut || hooks.keep_going())
                };
                match outcome {
                    quadratic_sieve::Outcome::Interrupted => return factors,
                    quadratic_sieve::Outcome::Failed => {}
                    quadratic_sieve::Outcome::Factor(f) => {
                        if let Some(m) = self.split(&mut factors, n.clone(), f, next_p) {
                            n = m;
                            if self.check_termination(&mut factors, &n, next_p) {
                                return factors;
                            }
                            curves = ecm_effort(&n);
                            sieved = false;
                        }
                        continue;
                    }
                }
            }
            // Nothing is left but curves of growing bounds.
            let (b1, num_curves) = self.escalating;
            self.escalating = (b1 * 5, num_curves * 4);
            curves.push((b1, num_curves));
        }
    }

    /// A factor `c` found by p-1, rho or ECM: factor it and trial-divide
    /// `n` by its primes. Returns the new `n`.
    fn split(
        &mut self,
        factors: &mut Factors,
        n: BigInt,
        c: BigInt,
        next_p: &BigInt,
    ) -> Option<BigInt> {
        let ps: Vec<BigInt> = if c < next_p * next_p || isprime(&c) {
            vec![c]
        } else {
            let o = self.o.clone();
            factorint_with(&c, &o, self.h).keys()
        };
        let (m, _) = small::trial(factors, n, &ps, false, self.h);
        Some(m)
    }

    fn check_termination(&mut self, factors: &mut Factors, n: &BigInt, next_p: &BigInt) -> bool {
        self.say("Check for termination");
        if n.is_one() {
            self.say(COMPLETE);
            return true;
        }
        // Trial division up to a limit returns the rest as it is, whether it
        // is prime or not. The tests for a prime take the cube of the number
        // of words, minutes for a hundred thousand bits, so a large rest is
        // only tested for a perfect power.
        let trial_only = self.o.limit.is_some() && !self.o.use_rho && !self.o.use_pm1;
        let tested = |n: &BigInt| !trial_only || n.bits() <= TESTED_BITS;
        if self.o.limit.is_some() {
            let words = usize::try_from(n.bits() / 64).unwrap_or(usize::MAX);
            let exponent = if tested(n) { 3 } else { 2 };
            bela_par::work::charge(words.saturating_pow(exponent) / 8);
            if bela_par::work::stop() {
                factors.set(n.clone(), 1);
                return true;
            }
        }
        if *n < next_p * next_p || (tested(n) && isprime(n)) {
            self.h.cache_set(n, n);
            factors.set(n.clone(), 1);
            self.say(COMPLETE);
            return true;
        }
        let np = next_p.to_u64().unwrap_or(u64::MAX);
        let Some((base, exp)) = perfect_power_max(n, np) else {
            return false;
        };
        if base < next_p * next_p || (tested(&base) && isprime(&base)) {
            self.h.cache_set(n, &base);
            factors.set(base, exp);
        } else {
            let facs = self.sub(&base, true, false);
            for (b, e) in facs.0 {
                self.say(factor_msg(&b, e));
                factors.set(b, exp * e);
            }
        }
        self.say(COMPLETE);
        true
    }
}

/// The primes in `[a, b)`.
fn prime_range(a: &BigInt, b: &BigInt) -> Vec<BigInt> {
    match (a.to_u64(), b.to_u64()) {
        // `sieve.primerange(a, b)`: the shared sieve grows.
        (Some(lo), Some(hi)) => crate::generate::global::sieve_primes(lo, hi)
            .into_iter()
            .map(BigInt::from)
            .collect(),
        _ => crate::generate::primerange(a, b),
    }
}
