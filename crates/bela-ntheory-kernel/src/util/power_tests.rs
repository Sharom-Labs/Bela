use super::*;

#[test]
fn removal_validates_factors_without_discarding_their_sign() {
    for n in [-24, 0, 8] {
        for p in [-4, -2, -1, 0, 1] {
            assert_eq!(
                remove_count(&big(n), &big(p)),
                Err("factor must be > 1".into())
            );
        }
    }
    assert_eq!(remove_count(&big(-24), &big(2)), Ok(3));
    assert_eq!(remove_count(&big(-24), &big(4)), Ok(1));
    assert_eq!(remove_count(&big(0), &big(2)), Ok(0));
}

#[test]
fn word_powers_match_bigint_across_signs_and_width_boundaries() {
    let wide = BigInt::one() << 128_u32;
    let bases = [
        -&wide,
        big(-1),
        big(0),
        big(1),
        BigInt::from(u64::MAX),
        BigInt::one() << 64_u32,
        wide.clone(),
    ];
    let exponents = [
        big(0),
        big(1),
        big(2),
        big(63),
        BigInt::from(u64::MAX),
        wide.clone(),
    ];
    let moduli = [
        big(1),
        big(2),
        big(3),
        big(17),
        BigInt::from(1_u64 << 32),
        BigInt::from((1_u64 << 32) + 15),
        BigInt::from(1_u64 << 63),
        BigInt::from((1_u64 << 63) + 13),
        BigInt::from(u64::MAX - 58),
        BigInt::from(u64::MAX - 1),
        BigInt::from(u64::MAX),
        big(-1),
        big(-17),
        -BigInt::from(u64::MAX),
        &wide + 51,
    ];
    for b in &bases {
        for e in &exponents {
            for m in &moduli {
                assert_eq!(modpow(b, e, m), b.modpow(e, m), "b={b}, e={e}, m={m}");
            }
        }
    }
}

#[test]
fn invalid_exponents_and_zero_moduli_keep_bigint_panics() {
    for (e, m) in [(-1, 17), (0, 0), (1, 0)] {
        let (b, e, m) = (big(2), big(e), big(m));
        assert!(std::panic::catch_unwind(|| modpow(&b, &e, &m)).is_err());
        assert!(std::panic::catch_unwind(|| b.modpow(&e, &m)).is_err());
    }
}

#[test]
fn inverse_powers_keep_inverse_and_nonunit_behavior() {
    for m in [2, 17, 256, 1009] {
        for b in [-17, -1, 0, 1, 2, 17, 1009] {
            for e in [-63, -2, -1, 0, 1, 2, 63] {
                let (b, e, m) = (big(b), big(e), big(m));
                let expected = if e.is_negative() {
                    invert(&b, &m).map(|v| v.modpow(&-&e, &m))
                } else {
                    Some(b.mod_floor(&m).modpow(&e, &m))
                };
                assert_eq!(pow_mod(&b, &e, &m), expected);
            }
        }
    }
}
