use crate::densearith::{dmp_mul, dmp_pow};
use crate::densebasic::Dmp;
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
        config.cases = if nightly { 1024 } else { 32 };
    }
    if !nightly && std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(0xB0D5);
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn short_lattice_preserves_exact_factor_multiplicities(
        a in -15i16..16, b in -15i16..16, copies in 1usize..4,
    ) {
        let k = &Dom::ZZ;
        // Stored irreducible factor forms: x^5 + 2a*x^2 + 2,
        // x^7 + 3b*x^4 + 3, and x^11 + 5*x^3 - 5 by Eisenstein.
        let dense = |f: &[i16]| Dmp::L(f.iter().map(|&v| Coef::Int(v.into())).collect());
        let a = dense(&[1, 0, 0, 2*a, 0, 2]);
        let b = dense(&[1, 0, 0, 3*b, 0, 0, 0, 3]);
        let c = dense(&[1, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, -5]);
        let f = dmp_mul(&dmp_pow(&a, copies, 0, k), &dmp_mul(&b, &c, 0, k), 0, k);
        let expected = (k.one(), vec![(a, copies), (b, 1), (c, 1)]);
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
