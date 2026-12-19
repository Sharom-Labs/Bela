use super::*;

#[test]
fn explicit_helper_retains_legacy_seeded_retry_failures() {
    for (n, a, b) in [(big(227), big(3).pow(7), big(5)), (big(7), big(6), big(6))] {
        assert!(discrete_log_pollard_rho(&n, &a, &b, None, 10, 0).is_err());
    }
}

#[test]
fn adaptive_rho_preserves_verified_logs_with_identical_random_starts() {
    for (n, order) in [(23_u64, 11_u64), (1019, 509)] {
        let modulus = WordModulus::new(n);
        for secret in [0, 1, order / 2, order - 1] {
            let (n, a, b, q) = (
                BigInt::from(n),
                BigInt::from(modulus.pow(4, secret)),
                big(4),
                BigInt::from(order),
            );
            for seed in [0, 5, 21] {
                let original = discrete_log_pollard_rho(&n, &a, &b, Some(&q), 10, seed);
                let adaptive = discrete_log_rho(&n, &a, &b, Some(&q), 10, seed, true);
                if let Ok(e) = &adaptive {
                    assert_eq!(*e, BigInt::from(secret));
                }
                if original.is_ok() {
                    assert_eq!(adaptive, original);
                }
            }
        }
    }
}

#[test]
fn bounded_cycle_detection_preserves_successful_floyd_retries() {
    let mut forced_fallbacks = 0;
    for n in [7, 23, 101, 1009] {
        let b = crate::residue::primitive_root_opt(&BigInt::from(n), true)
            .unwrap()
            .unwrap()
            .to_u64()
            .unwrap();
        let order = n - 1;
        let modulus = WordModulus::new(n);
        for secret in [0, 1, order / 3, order - 1] {
            let a = modulus.pow(b, secret);
            for eb in 0..5 {
                let ea = (2 * eb + 1) % order;
                let start = [modulus.mul(modulus.pow(b, eb), modulus.pow(a, ea)), eb, ea];
                let valid = |e: &u64| modulus.pow(b, *e) == a;
                let old = rho_u64_floyd(n, order, a, b, start).filter(valid);
                for new in [
                    rho_u64::<64>(n, order, a, b, start),
                    rho_u64::<1>(n, order, a, b, start),
                ] {
                    if let Some(e) = new {
                        assert_eq!(e, secret);
                    }
                    if old.is_some() {
                        assert_eq!(new, old);
                    }
                }
                if old.is_some() && rho_u64_stack::<1>(n, order, a, b, start).is_none() {
                    forced_fallbacks += 1;
                }
            }
        }
    }
    assert!(
        forced_fallbacks > 0,
        "tiny stack must exercise the Floyd fallback"
    );
}

#[test]
fn fixed_walk_matches_original_across_wide_moduli_and_partitions() {
    let mut seen = 0u8;
    let mut seed = 173u64;
    for n in [
        (1u64 << 32) + 1,
        (1u64 << 32) + 15,
        1u64 << 33,
        (1u64 << 63) - 25,
        (1u64 << 63) - 2,
    ] {
        for order in [2, 17, (1u64 << 63) - 1] {
            for _ in 0..8 {
                let mut next = || {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    seed
                };
                let (a, b) = (next() % n, next() % n);
                let mut old = [next() % n, next() % order, next() % order];
                let mut fixed = old;
                let modulus = WordModulus::new(n);
                let factors = [modulus.fixed(a), modulus.fixed(b)];
                for _ in 0..128 {
                    seen |= 1 << (old[0] % 3);
                    rho_step_u64(&mut old, modulus, order, a, b);
                    rho_step_fixed(&mut fixed, modulus, order, &factors);
                    assert_eq!(fixed, old);
                }
            }
        }
    }
    assert_eq!(seen, 7);
}

#[test]
fn word_steps_match_bigint_walk_including_boundary_exponents() {
    for n in [7, 101, 1009, (1u64 << 63) - 25] {
        for order in [2, 17, (1u64 << 63) - 1] {
            let (a, b) = (n - 2, n - 1);
            let mut word = [n - 1, order - 1, order - 1];
            let mut fixed = word;
            let modulus = WordModulus::new(n);
            let factors = [modulus.fixed(a), modulus.fixed(b)];
            let (mut x, mut eb, mut ea) = (
                big(n as i64 - 1),
                BigInt::from(order - 1),
                BigInt::from(order - 1),
            );
            for _ in 0..500 {
                rho_step_u64(&mut word, modulus, order, a, b);
                rho_step_fixed(&mut fixed, modulus, order, &factors);
                assert_eq!(fixed, word);
                rho_step(
                    &mut x,
                    &mut eb,
                    &mut ea,
                    &BigInt::from(a),
                    &BigInt::from(b),
                    &BigInt::from(n),
                    &BigInt::from(order),
                );
                assert_eq!(
                    word,
                    [
                        x.to_u64().unwrap(),
                        eb.to_u64().unwrap(),
                        ea.to_u64().unwrap()
                    ]
                );
            }
        }
    }
}

#[test]
fn word_smoothness_matches_big_integer_trial_division() {
    // Smooth and nonsmooth words, prime powers, and the factor base's own
    // primes, against the BigInt trial division.
    let fb = primes_in(2, 60);
    let mut seed = 0x51_7cc1_b727_220a_u64;
    let mut values = vec![
        1_u64,
        2,
        59,
        61,
        1 << 40,
        3_u64.pow(40),
        59_u64.pow(10),
        u64::MAX,
    ];
    for _ in 0..2000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let small = fb[(seed >> 58) as usize % fb.len()];
        values.push((seed >> 20) % 1_000_000 * small.pow(((seed >> 8) % 6) as u32));
    }
    let mut smooth = 0;
    for v in values.into_iter().filter(|&v| v > 0) {
        let word = smooth_exponents_u64(v, &fb);
        smooth += usize::from(word.is_some());
        assert_eq!(word, smooth_exponents_big(BigInt::from(v), &fb), "{v}");
    }
    assert!(smooth > 50, "{smooth}");
}
