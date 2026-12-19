use super::*;

#[test]
fn prime_power_residues_agree_across_the_unit_factorial_crossover() {
    for (p, q) in [(2, 20), (3, 11), (29, 7), (101, 10)] {
        let modulus = num_traits::pow(big(p), q as usize);
        // Cross from a full block at floor(q/2) to the interpolation region,
        // exercising both signs and moduli too wide for a machine word.
        let boundary = p * (q / 2 + 1);
        for n in [boundary - 1, boundary, boundary + 1] {
            let m = n / 2;
            let exact = (1..=m).fold(BigInt::one(), |value, k| value * (n + 1 - k) / k);
            assert_eq!(
                binomial_mod_prime_power(&big(n), &big(m), &big(p), q as u64),
                exact % &modulus,
                "n={n}, m={m}, p={p}, q={q}"
            );
        }
    }
}

#[test]
fn prime_power_residues_match_exact_binomial() {
    for n in 0..=24_u64 {
        let mut binomial = BigInt::one();
        for m in 0..=n {
            for p in [2, 3, 5, 7, 29] {
                for q in 1..=4 {
                    let p = big(p);
                    let modulus = num_traits::pow(p.clone(), q as usize);
                    assert_eq!(
                        binomial_mod_prime_power(&BigInt::from(n), &BigInt::from(m), &p, q),
                        &binomial % modulus,
                        "n={n}, m={m}, p={p}, q={q}"
                    );
                }
            }
            if m < n {
                binomial = binomial * (n - m) / (m + 1);
            }
        }
    }
}
