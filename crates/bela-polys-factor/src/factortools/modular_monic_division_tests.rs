use super::*;

#[test]
fn reduced_division_matches_full_integer_division() {
    let moduli = [
        BigInt::one(),
        BigInt::from(2),
        BigInt::from(4),
        BigInt::from(9),
        BigInt::from(256),
        (BigInt::one() << 127) + 3,
        (BigInt::one() << 512) - 1,
    ];
    let mut state = 713_u64;
    for modulus in moduli {
        for nf in 0..9 {
            for ng in 1..6 {
                for _ in 0..3 {
                    let mut coefficient = || {
                        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                        // Negative, unreduced inputs with many more bits
                        // than the modulus, as well as exact multiples.
                        let value = BigInt::from((state >> 8) as i64) * &modulus * &modulus
                            + BigInt::from(state % 5);
                        cz(if state & 1 == 0 { value } else { -value })
                    };
                    let f = dup_strip((0..nf).map(|_| coefficient()).collect());
                    let mut g: Dup = (0..ng).map(|_| coefficient()).collect();
                    g[0] = cz(1);
                    let (q, r) = dup_zz_monic_div_mod(&f, &g, &modulus).unwrap();
                    let (expected_q, expected_r) = dup_div(&f, &g, &ZZ).unwrap();
                    let reduce = |p: &[Coef]| dup_trunc(p, &cz(modulus.clone()), &ZZ).unwrap();
                    assert_eq!(reduce(&q), reduce(&expected_q));
                    assert_eq!(reduce(&r), reduce(&expected_r));
                    assert_eq!(reduce(&dup_add(&dup_mul(&q, &g, &ZZ), &r, &ZZ)), reduce(&f));
                    assert!(r.is_empty() || r.len() < g.len());
                    if f.len() >= g.len() {
                        assert!(
                            q.iter()
                                .chain(&r)
                                .all(|c| !z(c).is_negative() && z(c) < &modulus)
                        );
                    } else {
                        assert_eq!(r, f); // preserve the short-dividend path
                    }
                }
            }
        }
    }
}

#[test]
fn long_accumulators_preserve_constructed_quotients_and_remainders() {
    for modulus in [
        BigInt::from(9),
        (BigInt::one() << 27) + 3,
        (BigInt::one() << 59) + 7,
        (BigInt::one() << 62) + 3,
        (BigInt::one() << 127) + 3,
        (BigInt::one() << 512) - 1,
    ] {
        let mut g: Dup = (0..12).map(|i| cz(&modulus * (i - 5) + 7)).collect();
        g[0] = cz(1);
        for count in [1, 8, 32] {
            let q: Dup = (0..count)
                .map(|i| cz(&modulus * &modulus * (i + 1) - 3))
                .collect();
            let r: Dup = (0..g.len() - 1)
                .map(|i| cz(BigInt::from(i) * &modulus - 1))
                .collect();
            let f = dup_add(&dup_mul(&q, &g, &ZZ), &r, &ZZ);
            let (actual_q, actual_r) = dup_zz_monic_div_mod(&f, &g, &modulus).unwrap();
            let canonical =
                |p: &[Coef]| dup_strip(p.iter().map(|c| cz(z(c).mod_floor(&modulus))).collect());
            assert_eq!(actual_q, canonical(&q));
            assert_eq!(actual_r, canonical(&r));
        }
    }
}

#[test]
fn nonmonic_and_zero_divisors_keep_original_dispatch() {
    let f = vec![cz(1), cz(2), cz(3)];
    let g = vec![cz(2), cz(1)];
    assert_eq!(
        dup_zz_monic_div_mod(&f, &g, &BigInt::from(9)).unwrap(),
        dup_div(&f, &g, &ZZ).unwrap()
    );
    assert!(matches!(
        dup_zz_monic_div_mod(&f, &[], &BigInt::from(9)),
        Err(PolyError::ZeroDivision)
    ));
}
