use super::*;

fn lcg_words(seed: u64, len: usize) -> Vec<u64> {
    let mut s = seed;
    (0..len)
        .map(|_| {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            s ^ (s >> 29)
        })
        .collect()
}

#[test]
fn transforms_multiply_exactly() {
    for (la, lb) in [
        (1, 1),
        (1, 7),
        (5, 3),
        (100, 100),
        (1000, 333),
        (4097, 4095),
    ] {
        let a = from_words(&lcg_words(la as u64, la));
        let b = from_words(&lcg_words(lb as u64 + 99, lb));
        assert_eq!(from_words(&ntt::mul(&words(&a), Some(&words(&b)))), &a * &b);
        assert_eq!(from_words(&ntt::mul(&words(&a), None)), &a * &a);
    }
    // All-ones words: the largest coefficients.
    let a = from_words(&vec![u64::MAX; 3000]);
    assert_eq!(from_words(&ntt::mul(&words(&a), Some(&words(&a)))), &a * &a);
}

#[test]
fn factorial_matches_naive() {
    let mut f = BigUint::one();
    for n in 0..=600u64 {
        if n > 0 {
            f *= n;
        }
        assert_eq!(factorial(n), f, "{n}!");
    }
    let mut f = BigUint::one();
    for k in 2..=20000u64 {
        f *= k;
    }
    assert_eq!(factorial(20000), f);
    for n in 0..300u64 {
        let mut d = BigUint::one();
        let mut k = n;
        while k > 1 {
            d *= k;
            k -= 2;
        }
        assert_eq!(double_factorial(n), d, "{n}!!");
    }
}

#[test]
fn products() {
    let xs: Vec<BigUint> = (1..50u64).map(|k| BigUint::from(k * 1_000_003)).collect();
    let mut f = BigUint::one();
    for x in &xs {
        f *= x;
    }
    assert_eq!(product(&xs), f);
    assert_eq!(
        product_small(1..=100),
        (1..=100u64).fold(BigUint::one(), |a, k| a * k)
    );
}
