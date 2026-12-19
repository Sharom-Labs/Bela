use super::*;

#[test]
fn prime_power_roots_match_exhaustive_search() {
    for p in [2u32, 3, 5, 7] {
        for k in 1..=4 {
            let modulus = p.pow(k);
            for n in 1..=6 {
                for a in 0..=12 {
                    let expected: Vec<BigInt> = (0..modulus)
                        .filter(|&r| {
                            BigInt::from(r).modpow(&big(n), &BigInt::from(modulus))
                                == big(a).mod_floor(&BigInt::from(modulus))
                        })
                        .map(BigInt::from)
                        .collect();
                    assert_eq!(
                        nthroot_mod_prime_power(&big(a), &big(n), &BigInt::from(p), k as u64)
                            .unwrap(),
                        expected,
                        "a={a}, n={n}, p={p}, k={k}"
                    );
                }
            }
        }
    }
}
