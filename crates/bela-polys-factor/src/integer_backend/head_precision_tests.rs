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
        config.cases = if nightly { 1024 } else { 12 };
    }
    if !nightly && std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(0xE871);
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn early_reconstruction_recovers_the_large_complement(
        shift in 16i64..37, tail in -7i64..8,
    ) {
        let k = &Dom::ZZ;
        let z = |x: i64| Coef::Int(x.into());
        // Stored even coefficients of the degree-32 norm for the first
        // five square roots of primes. All 32 conjugates are distinct.
        let even = [1, -448, 84864, -9028096, 602397952, -26625650688,
            801918722048, -16665641517056, 239210760462336, -2349014746136576,
            15459151516270592, -65892492886671360, 172580952324702208,
            -255690851718529024, 183876928237731840, -44660812492570624,
            2000989041197056];
        let norm: Vec<_> = even.into_iter().flat_map(|c| [z(c), z(0)]).take(33).collect();
        let large = Dmp::L(dup_shift(&norm, &z(shift), k));
        let small = Dmp::L(vec![z(1), z(0), z(3*tail), z(3)]); // Eisenstein at 3
        let f = dmp_mul(&large, &small, 0, k);
        let expected = (k.one(), vec![(small, 1), (large, 1)]);
        let factor = || dmp_factor_list(&f, 0, k).unwrap();
        let actual = bela_polys::integer_backend::with_rust(factor);
        prop_assert_eq!(&actual, &expected);
        #[cfg(all(feature = "flint", not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))))]
        prop_assert_eq!(super::tests::flint_factor(super::IntegerPoly::Uni(f.leaf())).unwrap(), expected);
    }
}
