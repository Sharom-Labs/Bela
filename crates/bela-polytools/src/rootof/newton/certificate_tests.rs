use super::*;

#[test]
fn dyadic_certificate_matches_general_rational_bound() {
    crate::test_support::install_subsystems();
    let dyadic = |n: i64, bits: usize| Q::new(n.into(), BigInt::one() << bits);
    for degree in 1..=8 {
        for seed in 1..=8 {
            let mut f: Key = (0..=degree)
                .map(|i| BigInt::from((seed * (i + 1)) % 11 - 5))
                .collect();
            f[0] = (seed % 3 + 1).into();
            for bits in [0, 5, 53, 127] {
                let center = (dyadic(seed - 5, bits), dyadic(seed % 3 - 1, bits / 2));
                let radius = dyadic(1, bits + 3);
                assert_eq!(
                    dominates_linear(&f, &center, &radius),
                    rational_bound(&f, &center, &radius)
                );
            }
        }
    }
    // Exact complex roots: successful certificates, equality boundaries
    // and oversized radii that must be rejected, including large integers.
    for a in [-3, 0, 3] {
        for bits in [0, 8, 64, 256] {
            let scale = BigInt::one() << (2usize * bits);
            let f = vec![scale.clone(), &scale * (-2 * a), &scale * (a * a) + 1];
            let center = (Q::from_integer(a.into()), dyadic(1, bits));
            for n in [1, 8, 16, 32, 64] {
                let radius = dyadic(n, bits + 4);
                assert_eq!(
                    dominates_linear(&f, &center, &radius),
                    rational_bound(&f, &center, &radius)
                );
            }
            assert!(dominates_linear(&f, &center, &dyadic(1, bits + 4)));
            assert!(!dominates_linear(&f, &center, &dyadic(2, bits)));
        }
    }
}

#[test]
fn nondyadic_proposals_retain_general_rational_certification() {
    crate::test_support::install_subsystems();
    let f = vec![1.into(), 0.into(), 1.into()];
    let radius = Q::new(1.into(), 3.into());
    let center = (Q::zero(), Q::one());
    assert_eq!(dyadic_dominates_linear(&f, &center, &radius), None);
    assert!(dominates_linear(&f, &center, &radius));
}
