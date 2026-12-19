use super::*;

#[test]
fn native_residues_match_bigint_including_full_width_carries() {
    for n in [
        2,
        4,
        127,
        (1_u64 << 32) - 1,
        (1_u64 << 32) + 1,
        (1_u64 << 63) - 1,
        (1_u64 << 63) + 1,
        u64::MAX - 1,
        u64::MAX,
    ] {
        let ring = NativeRing::new(n);
        let modulus = BigInt::from(n);
        let values = [
            -&modulus - 1,
            BigInt::from(-1),
            BigInt::from(0),
            BigInt::one(),
            &modulus / 2,
            &modulus - 1,
            &modulus + 1,
        ];
        for a in &values {
            for b in &values {
                let (x, y) = (ring.encode(a), ring.encode(b));
                for (actual, expected) in [
                    (ring.mul(&x, &y), (a * b).mod_floor(&modulus)),
                    (ring.add(&x, &y), (a + b).mod_floor(&modulus)),
                    (ring.sub(&x, &y), (a - b).mod_floor(&modulus)),
                ] {
                    assert!(actual < n);
                    assert_eq!(ring.decode(actual), expected);
                }
            }
        }
    }
}

#[test]
fn full_width_products_sums_and_differences_match_bigint() {
    let mut state = 592_u128;
    let mut moduli = vec![3, 5, 17, u128::MAX, u128::MAX - 2];
    for bits in [31, 32, 63, 64, 65, 95, 96, 127] {
        moduli.push((1_u128 << bits) - 1);
        moduli.push((1_u128 << bits) + 1);
    }
    for _ in 0..64 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        moduli.push(state | 3);
    }
    for n in moduli {
        let ring = WordRing::new(n);
        let modulus = BigInt::from(n);
        let inverse_radix = crate::util::invert(&(BigInt::one() << 128), &modulus).unwrap();
        let mut values = vec![0, 1, n / 2, n - 2, n - 1];
        for _ in 0..8 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            values.push(state % n);
        }
        for a in &values {
            for b in &values {
                let (aa, bb) = (BigInt::from(*a), BigInt::from(*b));
                assert_eq!(
                    BigInt::from(ring.mul(a, b)),
                    (&aa * &bb * &inverse_radix).mod_floor(&modulus)
                );
                let (x, y) = (ring.encode(&aa), ring.encode(&bb));
                assert!(ring.add(&x, &y) < n);
                assert!(ring.sub(&x, &y) < n);
                let product = ring.mul(&x, &y);
                assert!(product < n);
                assert_eq!(ring.decode(product), (&aa * &bb).mod_floor(&modulus));
                assert_eq!(
                    ring.decode(ring.add(&x, &y)),
                    (&aa + &bb).mod_floor(&modulus)
                );
                assert_eq!(
                    ring.decode(ring.sub(&x, &y)),
                    (&aa - &bb).mod_floor(&modulus)
                );
            }
        }
        let negative = -&modulus - 7;
        assert_eq!(
            ring.decode(ring.encode(&negative)),
            negative.mod_floor(&modulus)
        );
    }
}
