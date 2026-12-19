use super::*;

#[test]
fn reciprocal_products_match_division_at_every_word_width() {
    let mut state = 173_u64;
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state
    };
    for bits in 1..=64 {
        let top = 1_u64 << (bits - 1);
        for n in [
            top,
            top.saturating_sub(1).max(1),
            top.saturating_add(1),
            u64::MAX >> (64 - bits),
            (next() & (u64::MAX >> (64 - bits))) | 1,
            ((next() & (u64::MAX >> (64 - bits))) & !1).max(2),
        ] {
            let modulus = WordModulus::new(n);
            let edges = [0, 1 % n, n / 2, n - 1];
            for a in edges {
                for b in edges {
                    assert_eq!(
                        modulus.mul(a, b),
                        ((a as u128 * b as u128) % n as u128) as u64
                    );
                }
            }
            for _ in 0..512 {
                let (a, b) = (next() % n, next() % n);
                assert_eq!(
                    modulus.mul(a, b),
                    ((a as u128 * b as u128) % n as u128) as u64,
                    "n={n}, a={a}, b={b}"
                );
            }
        }
    }
}

#[test]
fn powers_match_arbitrary_precision_at_word_boundaries() {
    use num_bigint::BigInt;
    use num_traits::ToPrimitive as _;
    for n in [
        1,
        2,
        3,
        17,
        (1 << 32) - 1,
        1 << 32,
        (1 << 63) - 1,
        1 << 63,
        u64::MAX - 58,
        u64::MAX,
    ] {
        let modulus = WordModulus::new(n);
        for base in [0, 1, 2, n - 1, n, u64::MAX] {
            for exponent in [0, 1, 2, 63, 64, 1 << 63, u64::MAX] {
                let expected = BigInt::from(base).modpow(&BigInt::from(exponent), &BigInt::from(n));
                assert_eq!(modulus.pow(base, exponent), expected.to_u64().unwrap());
            }
        }
    }
}

#[test]
fn fixed_factors_preserve_ordinary_residues_at_all_widths() {
    let mut state = 173u64;
    for bits in 1..=64 {
        let top = 1u64 << (bits - 1);
        for n in [
            top,
            top.saturating_add(1),
            top.saturating_add(17),
            u64::MAX >> (64 - bits),
        ] {
            let modulus = WordModulus::new(n);
            for factor in [0, 1 % n, n / 2, n - 1] {
                let fixed = modulus.fixed(factor);
                for value in [0, 1 % n, n / 2, n - 1].into_iter().chain((0..64).map(|_| {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    state % n
                })) {
                    assert_eq!(
                        fixed.mul(value),
                        (value as u128 * factor as u128 % n as u128) as u64,
                        "n={n} factor={factor} value={value}"
                    );
                }
            }
        }
    }
}

#[test]
fn small_moduli_are_exhaustive() {
    for n in 1..100 {
        let modulus = WordModulus::new(n);
        for a in 0..n {
            for b in 0..n {
                assert_eq!(modulus.mul(a, b), a * b % n);
            }
        }
    }
}
