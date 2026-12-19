//! Products of large integers: a multiplication that switches from
//! num-bigint's Toom-3 to number-theoretic transforms for large operands,
//! balanced products of many words, and `n!`.

mod ntt;

pub use ntt::matrix::{Term as MatrixTerm, square as square_polynomial_matrix};

use num_bigint::BigUint;
use num_traits::One as _;

/// The shorter operand's length in words from which the transforms beat
/// num-bigint's Toom-3.
const NTT_THRESHOLD: usize = 400;

fn words(x: &BigUint) -> Vec<u64> {
    x.to_u64_digits()
}

fn from_words(v: &[u64]) -> BigUint {
    let mut digits = Vec::with_capacity(v.len() * 2);
    for &w in v {
        digits.push(w as u32);
        digits.push((w >> 32) as u32);
    }
    BigUint::new(digits)
}

/// `a b`.
pub fn mul(a: &BigUint, b: &BigUint) -> BigUint {
    let (la, lb) = (a.bits().div_ceil(64), b.bits().div_ceil(64));
    if la.min(lb) < NTT_THRESHOLD as u64 {
        return a * b;
    }
    let (wa, wb) = (words(a), words(b));
    from_words(&ntt::mul(&wa, Some(&wb)))
}

/// `a^2`.
pub fn sqr(a: &BigUint) -> BigUint {
    if a.bits().div_ceil(64) < NTT_THRESHOLD as u64 {
        return a * a;
    }
    from_words(&ntt::mul(&words(a), None))
}

/// The product of `xs` by a balanced tree, so that the operands of every
/// product have similar sizes.
pub fn product(xs: &[BigUint]) -> BigUint {
    match xs.len() {
        0 => BigUint::one(),
        1 => xs[0].clone(),
        2 => mul(&xs[0], &xs[1]),
        n => {
            let (l, r) = xs.split_at(n / 2);
            mul(&product(l), &product(r))
        }
    }
}

/// The product of the numbers `ks` (each below `2^32`): consecutive ones
/// are packed into words before the balanced tree.
pub fn product_small(ks: impl IntoIterator<Item = u64>) -> BigUint {
    let mut packed = vec![];
    let mut acc = 1u64;
    for k in ks {
        match acc.checked_mul(k) {
            Some(p) => acc = p,
            None => {
                packed.push(acc);
                acc = k;
            }
        }
    }
    packed.push(acc);
    product_words(&packed)
}

fn product_words(ws: &[u64]) -> BigUint {
    if ws.len() <= 16 {
        let mut r = BigUint::one();
        for &w in ws {
            r *= w;
        }
        return r;
    }
    let (l, r) = ws.split_at(ws.len() / 2);
    mul(&product_words(l), &product_words(r))
}

/// The product of the odd numbers in `(lo, hi]`.
fn odd_product(lo: u64, hi: u64) -> BigUint {
    let first = (lo + 1) | 1;
    if first > hi {
        return BigUint::one();
    }
    product_small((first..=hi).step_by(2))
}

/// `n!`: the odd part by the prime swing, `odd(n!) = odd((n/2)!)^2
/// odd(swing(n))` with `swing(n) = n! / ((n/2)!)^2` the product of the
/// prime powers `p^e`, `e = sum_k (n / p^k mod 2)` (Luschny), shifted by
/// the power of two `n - popcount(n)`. The squares halve the work of the
/// largest products.
pub fn factorial(n: u64) -> BigUint {
    if n < 2 {
        return BigUint::one();
    }
    if n <= 20 {
        return BigUint::from((2..=n).product::<u64>());
    }
    let primes = odd_primes_upto(n);
    odd_factorial(n, &primes) << (n - n.count_ones() as u64)
}

/// The odd part of `n!`, with `primes` the odd primes up to at least `n`.
fn odd_factorial(n: u64, primes: &[u64]) -> BigUint {
    if n <= 20 {
        let f = (2..=n.max(1)).product::<u64>();
        return BigUint::from(f >> f.trailing_zeros());
    }
    let half = odd_factorial(n / 2, primes);
    mul(&sqr(&half), &odd_swing(n, primes))
}

/// The odd part of `swing(n)`.
fn odd_swing(n: u64, primes: &[u64]) -> BigUint {
    let end = primes.partition_point(|&p| p <= n);
    product_small(primes[..end].iter().filter_map(|&p| {
        // p^e with e = sum_k (n / p^k mod 2); every factor is below n.
        let mut q = n / p;
        let mut f = 1u64;
        while q > 0 {
            if q & 1 == 1 {
                f *= p;
            }
            q /= p;
        }
        (f > 1).then_some(f)
    }))
}

/// The odd primes up to `n`, by a sieve of Eratosthenes on odd numbers.
fn odd_primes_upto(n: u64) -> Vec<u64> {
    let n = n as usize;
    // composite[i] marks 2 i + 1.
    let mut composite = vec![false; n / 2 + 1];
    let mut i = 1;
    while (2 * i + 1) * (2 * i + 1) <= n {
        if !composite[i] {
            let p = 2 * i + 1;
            let mut j = p * p / 2;
            while j <= n / 2 {
                composite[j] = true;
                j += p;
            }
        }
        i += 1;
    }
    (1..=n.saturating_sub(1) / 2)
        .filter(|&i| !composite[i])
        .map(|i| (2 * i + 1) as u64)
        .collect()
}

/// `n!!`: `(n/2)! 2^(n/2)` for even `n`, the odd numbers' product for
/// odd `n`.
pub fn double_factorial(n: u64) -> BigUint {
    if n % 2 == 0 {
        factorial(n / 2) << (n / 2)
    } else {
        odd_product(0, n)
    }
}

#[cfg(test)]
mod tests;
