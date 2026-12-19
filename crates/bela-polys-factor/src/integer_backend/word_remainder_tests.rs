use crate::densearith::dmp_mul;
use crate::densebasic::Dmp;
use crate::domain::{Coef, Dom};
use crate::factortools::dmp_factor_list;
use num_bigint::BigInt;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let nightly = std::env::var_os("BELA_FLINT_NIGHTLY").is_some();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = if nightly { 1024 } else { 32 };
    }
    if !nightly && std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(0x5E1);
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn word_modulus_factorization_matches_stored_factors(
        a in prop::collection::vec(-8i16..9, 10),
        b in prop::collection::vec(-8i16..9, 13),
        height in 10u32..38,
    ) {
        let k = &Dom::ZZ;
        // Eisenstein references with different degrees and moderate
        // coefficient heights, so the canonical factor order is known.
        let eisenstein = |tail: Vec<i16>, prime: i16, shift| {
            Dmp::L(std::iter::once(k.one())
                .chain(tail.into_iter().map(|c| Coef::Int(BigInt::from(prime*c) << shift)))
                .chain(std::iter::once(Coef::Int(prime.into())))
                .collect())
        };
        let a = eisenstein(a, 2, 0u32);
        let b = eisenstein(b, 3, height);
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        let factor = || dmp_factor_list(&f, 0, k).unwrap();
        #[cfg(all(feature = "flint", not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))))]
        let actual = bela_polys::integer_backend::with_rust(factor);
        #[cfg(not(all(feature = "flint", not(any(target_family = "wasm", target_os = "none", target_os = "uefi")))))]
        let actual = factor();
        prop_assert_eq!(&actual, &expected);
        #[cfg(all(feature = "flint", not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))))]
        prop_assert_eq!(super::tests::flint_factor(super::IntegerPoly::Uni(f.leaf())).unwrap(), expected);
    }
}
