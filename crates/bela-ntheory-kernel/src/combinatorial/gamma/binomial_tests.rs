use super::*;

fn reference(n: &BigInt, k: u64) -> BigInt {
    let mut r = BigInt::one();
    for i in 1..=k {
        r = r * (n - k + i) / BigInt::from(i);
    }
    r
}

#[test]
fn sieved_binomial_matches_exact_recurrence() {
    for n in [0, 1, 127, 128, 129, 255, 256, 1000, 4096, u64::MAX] {
        for k in [0, 1, 2, 17, 127, 128, 129, 237, 256] {
            if k <= n {
                let n = BigInt::from(n);
                assert_eq!(int_binomial(&n, k), reference(&n, k), "n={n}, k={k}");
            }
        }
    }
    for n in [128, 255, 256, 1000] {
        assert_eq!(int_binomial(&BigInt::from(n), n), BigInt::one());
    }
    let big = (BigInt::one() << 150) + 123;
    assert_eq!(int_binomial(&big, 129), reference(&big, 129));
}

#[test]
fn large_binomial_matches_independent_modular_product() {
    const N: u64 = 33_333_333;
    const K: u64 = 100_003;
    const P: u64 = 1_000_000_007;
    let mut numerator = 1u64;
    let mut denominator = 1u64;
    for i in 1..=K {
        numerator = numerator * (N - K + i) % P;
        denominator = denominator * i % P;
    }
    let inverse = BigInt::from(denominator).modpow(&BigInt::from(P - 2), &BigInt::from(P));
    let expected = (BigInt::from(numerator) * inverse) % P;
    assert_eq!(int_binomial(&BigInt::from(N), K) % P, expected);
}
