use crate::densearith::dmp_mul;
use crate::densebasic::Dmp;
use crate::densetools::dup_shift;
use crate::domain::{Coef, Dom};
use crate::factortools::dmp_factor_list;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let nightly = std::env::var_os("BELA_FLINT_NIGHTLY").is_some();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = if nightly { 1024 } else { 24 };
    }
    if !nightly && std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(0x6A11);
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn factorization_preserves_shifted_norm_products(
        shift in -4i32..5, tail in -12i32..13,
    ) {
        let k = &Dom::ZZ;
        let coeffs = |cs: &[i32]| cs.iter().map(|&c| Coef::Int(c.into())).collect::<Vec<_>>();
        // Stored degree-16 minimal polynomial from the independent sign
        // choices of sqrt(2)+sqrt(3)+sqrt(5)+sqrt(7); translation preserves it.
        let norm = coeffs(&[1, 0, -136, 0, 6476, 0, -141912, 0, 1513334, 0,
            -7453176, 0, 13950764, 0, -5596840, 0, 46225]);
        let a = Dmp::L(dup_shift(&norm, &Coef::Int(shift.into()), k));
        let b = Dmp::L(coeffs(&[1, 0, 3*tail, 3])); // Eisenstein at 3
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(b, 1), (a, 1)]);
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
