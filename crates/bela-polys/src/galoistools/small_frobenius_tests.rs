use super::*;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        rng_seed: RngSeed::Fixed(0xF20B),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn small_prime_frobenius_and_gcd_match_generic_kernels(
        p in prop::sample::select(vec![2u64, 3, 5, 17, 251]),
        tail in prop::collection::vec(any::<u8>(), 24..41),
        data in prop::collection::vec(any::<u8>(), 0..53),
    ) {
        let g: Gf = std::iter::once(1)
            .chain(tail.into_iter().map(|c| u64::from(c) % p))
            .collect();
        let f = gf_strip(data.into_iter().map(|c| u64::from(c) % p).collect());
        let ordinary = gf_frobenius_monomial_base(&g, p).unwrap();
        let packed = FactorFrobenius::new(&g, p).unwrap();
        prop_assert_eq!(packed.apply(&f, &g, p).unwrap(), gf_frobenius_map(&f, &g, &ordinary, p).unwrap());
        prop_assert_eq!(packed.gcd(&f, &g, p).unwrap(), gf_gcd(&f, &g, p).unwrap());
    }
}
