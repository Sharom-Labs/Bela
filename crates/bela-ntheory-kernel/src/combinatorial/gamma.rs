//! Exact factorial, binomial, Bernoulli and harmonic coefficients.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

/// `n!` (odd part by balanced products, large ones by transforms).
pub fn int_factorial(n: u64) -> BigInt {
    BigInt::from(bela_mp::bigprod::factorial(n))
}

/// `n!!` for `n >= 0`.
pub fn int_factorial2(n: u64) -> BigInt {
    BigInt::from(bela_mp::bigprod::double_factorial(n))
}

/// `binomial(n, k)` for integers `0 <= k <= n`.
pub fn int_binomial(n: &BigInt, k: u64) -> BigInt {
    if (128..=1_000_000).contains(&k)
        && let Some(n) = n.to_u64().filter(|n| k <= *n)
    {
        return binomial_sieved(n, k);
    }
    let mut d = n - BigInt::from(k);
    let mut r = BigInt::one();
    for i in 1..=k {
        d += 1;
        r *= &d;
        r /= i;
    }
    r
}

/// Cancel k!'s prime factors in the numerator interval *before* constructing
/// large integers. Balanced multiplication then avoids k divisions of a
/// steadily growing integer. Sieve only up to k, not the potentially huge n.
fn binomial_sieved(n: u64, k: u64) -> BigInt {
    let start = n - k + 1;
    let mut numerators: Vec<u64> = (0..k).map(|i| start + i).collect();
    let mut factors = Vec::new();
    for p in crate::generate::sieve(k as usize + 1) {
        let offset = (p - start % p) % p;
        let mut exponent = 0;
        for i in (offset as usize..numerators.len()).step_by(p as usize) {
            while numerators[i] % p == 0 {
                numerators[i] /= p;
                exponent += 1;
            }
        }
        let mut quotient = k / p;
        while quotient != 0 {
            exponent -= quotient;
            quotient /= p;
        }
        if exponent != 0 {
            factors.push(BigInt::from(p).pow(exponent as u32));
        }
    }
    factors.extend(numerators.into_iter().filter(|n| *n > 1).map(BigInt::from));
    fn product(factors: &[BigInt]) -> BigInt {
        if factors.len() <= 16 {
            return factors.iter().fold(BigInt::one(), |a, b| a * b);
        }
        let middle = factors.len() / 2;
        product(&factors[..middle]) * product(&factors[middle..])
    }
    product(&factors)
}

/// The Bernoulli numbers `B_0 .. B_n` with SymPy's `B_1 = +1/2`.
pub fn bernoulli_numbers(n: usize) -> Vec<BigRational> {
    // Akiyama-Tanigawa gives B_n with B_1 = +1/2.
    let mut a: Vec<BigRational> = Vec::with_capacity(n + 1);
    let mut out = Vec::with_capacity(n + 1);
    for m in 0..=n {
        a.push(BigRational::new(BigInt::one(), BigInt::from(m + 1)));
        for j in (1..=m).rev() {
            let t = (&a[j - 1] - &a[j]) * BigRational::from_integer(BigInt::from(j));
            a[j - 1] = t;
        }
        out.push(a[0].clone());
    }
    out
}

/// The coefficients of the Bernoulli polynomial `B_n(x)`, constant term
/// first.
pub fn bernoulli_poly_coeffs(n: usize) -> Vec<BigRational> {
    let mut b = bernoulli_numbers(n);
    if n >= 1 {
        b[1] = -b[1].clone();
    }
    // B_n(x) = sum(C(n, k) * B_(n-k) * x**k)
    let mut out = Vec::with_capacity(n + 1);
    let mut c = BigInt::one();
    for k in 0..=n {
        out.push(BigRational::from_integer(c.clone()) * &b[n - k]);
        c = c * BigInt::from(n - k) / BigInt::from(k + 1);
    }
    out
}

/// `harmonic(n, m)` for integers `n >= 0` and `m`: `sum(1/k**m, k=1..n)`.
pub fn harmonic_rational(n: u64, m: i64) -> BigRational {
    if m >= 1 {
        // Over the common denominator lcm(1..n)**m, reducing once: adding
        // term by term reduces every partial sum with a GCD of thousands
        // of digits (harmonic(10**4) took seconds).
        use num_integer::Integer as _;
        let mut l = BigInt::one();
        for k in 2..=n {
            let r = (&l % k).to_u64().expect("a remainder below k");
            let g = num_integer::gcd(r, k);
            if g != k {
                l *= k / g;
            }
        }
        let mu = m as usize;
        let lm = num_traits::pow(l, mu);
        let mut s = BigInt::zero();
        for k in 1..=n {
            s += &lm / num_traits::pow(BigInt::from(k), mu);
        }
        if s.is_zero() {
            return BigRational::zero();
        }
        // Euclid's first step keeps the binary GCD's operands balanced.
        let g = if s.bits() >= lm.bits() {
            lm.gcd(&(&s % &lm))
        } else {
            s.gcd(&(&lm % &s))
        };
        return BigRational::new_raw(s / &g, lm / g);
    }
    let mut s = BigRational::zero();
    for k in 1..=n {
        let kb = BigRational::from_integer(BigInt::from(k));
        let t = if m >= 0 {
            num_traits::pow(kb, m as usize).recip()
        } else {
            num_traits::pow(kb, (-m) as usize)
        };
        s += t;
    }
    s
}

#[cfg(test)]
#[path = "gamma/binomial_tests.rs"]
mod binomial_tests;

#[cfg(test)]
#[path = "gamma/coefficient_tests.rs"]
mod coefficient_tests;
