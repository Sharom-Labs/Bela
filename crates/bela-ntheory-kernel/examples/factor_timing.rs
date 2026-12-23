//! Time `factorint` on one number: `factor_timing N` or
//! `factor_timing semiprime DIGITS [SEED]` (a product of two primes of
//! about half the digits each, the same for every run). With `--sieve` the
//! quadratic sieve runs alone.

use std::time::Instant;

use num_bigint::BigInt;

/// A number of `digits` pseudo-random digits (a fixed xorshift stream).
fn random_digits(digits: u32, state: &mut u64) -> BigInt {
    let mut n = BigInt::from(0);
    for i in 0..digits {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        let d = (*state >> 33) % 10;
        n = n * 10 + if i == 0 { 1 + d % 9 } else { d };
    }
    n
}

/// A product of two primes with exactly `digits` digits.
fn semiprime(digits: u32, seed: u64) -> BigInt {
    let low = digits / 2;
    let high = digits - low;
    let mut state = 0x9e37_79b9_7f4a_7c15 ^ (u64::from(digits) << 8) ^ seed;
    loop {
        let p = bela_ntheory_kernel::nextprime(&random_digits(low, &mut state));
        let q = bela_ntheory_kernel::nextprime(&random_digits(high, &mut state));
        let n = p * q;
        if n.to_string().len() == digits as usize {
            return n;
        }
    }
}

/// Prints a semiprime of each requested size instead of factoring.
fn print_semiprimes(sizes: &[u32], seeds: u64) {
    for &digits in sizes {
        for seed in 0..seeds {
            println!("{digits} {seed} {}", semiprime(digits, seed));
        }
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let sieve_only = args.iter().any(|a| a == "--sieve");
    args.retain(|a| a != "--sieve");
    if args[0] == "list" {
        let sizes: Vec<u32> = args[1..]
            .iter()
            .map(|a| a.parse().expect("digits"))
            .collect();
        print_semiprimes(&sizes, 3);
        return;
    }
    let n: BigInt = if args[0] == "semiprime" {
        let digits = args[1].parse().expect("digits");
        semiprime(digits, args.get(2).map_or(0, |s| s.parse().expect("seed")))
    } else {
        args[0].parse().expect("an integer")
    };
    let start = Instant::now();
    if sieve_only {
        let f = bela_ntheory_kernel::factor::quadratic_sieve::sieve_factor(n.magnitude());
        println!(
            "{n}: sieve {f:?} in {:.3} s wall",
            start.elapsed().as_secs_f64()
        );
        return;
    }
    let factors = bela_ntheory_kernel::factorint(&n);
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "{n} ({} digits): {factors:?} in {elapsed:.3} s wall",
        n.to_string().len()
    );
}
