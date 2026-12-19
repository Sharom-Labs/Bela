//! Certified factorization samples run in every build; FLINT adds an
//! independent implementation comparison without replacing the exact claims.

use crate::densearith::dmp_mul;
use crate::densebasic::{Dmp, dmp_from_dict};
use crate::domain::{Coef, Dom};
use crate::factortools::{Factors, dmp_factor_list};
use num_bigint::BigInt;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

pub(super) fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let nightly = std::env::var_os("BELA_FLINT_NIGHTLY").is_some();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = if nightly { 1024 } else { 32 };
    }
    if !nightly && std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(0xF11A7);
    }
    config
}

pub(super) fn sample(level: usize, terms: &[(usize, usize, usize, i16)], shift: u32) -> Dmp {
    use std::collections::BTreeMap;
    let mut coeffs = BTreeMap::<_, BigInt>::new();
    for &(x, y, z, c) in terms {
        let exps = [x, y, z][..=level].to_vec();
        *coeffs.entry(exps).or_default() += BigInt::from(c) << if x == 0 { shift } else { 0 };
    }
    let terms: Vec<_> = coeffs.into_iter().map(|(m, c)| (m, Coef::Int(c))).collect();
    dmp_from_dict(&terms, level, &Dom::ZZ)
}

fn check(f: &Dmp, expected: (Coef, Factors<Dmp>)) -> Result<(), TestCaseError> {
    let factor = || dmp_factor_list(f, 0, &Dom::ZZ).unwrap();
    #[cfg(all(
        feature = "flint",
        not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))
    ))]
    let actual = bela_polys::integer_backend::with_rust(factor);
    #[cfg(not(all(
        feature = "flint",
        not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))
    )))]
    let actual = factor();
    prop_assert_eq!(&actual, &expected);
    #[cfg(all(
        feature = "flint",
        not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))
    ))]
    {
        use super::IntegerPoly;
        let flint = super::tests::flint_factor(IntegerPoly::Uni(f.leaf())).unwrap();
        prop_assert_eq!(flint, expected);
    }
    Ok(())
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn early_prime_selection_keeps_order_with_bad_first_primes(
        offset in -12i16..13, extra in 1i16..9,
    ) {
        let k = &Dom::ZZ;
        // These Eisenstein factors meet at their zero root modulo 2 and
        // 3. The coefficients deliberately make those primes unusable.
        let a = sample(0, &[(11, 0, 0, 1), (7, 0, 0, 6*offset), (0, 0, 0, 6)], 0);
        let b = sample(0, &[(13, 0, 0, 1), (9, 0, 0, 6*extra), (0, 0, 0, -6)], 0);
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        check(&f, expected)?;
    }


    #[test]
    fn fractional_step_hensel_recovers_nonmonic_integer_factors(
        coefficients in prop::collection::vec(-6i16..7, 8),
        height in 1u32..96,
    ) {
        let k = &Dom::ZZ;
        // Exact reference factors: nonmonic primitive polynomials
        // satisfying Eisenstein at 2 and 3, with independent signed tails.
        let poly = |lead: i16, p: i16, shift: u32, tail: &[i16]| {
            Dmp::L(std::iter::once(Coef::Int(lead.into()))
                .chain(tail.iter().map(|&c| Coef::Int(BigInt::from(p*c) << shift)))
                .chain(std::iter::once(Coef::Int(p.into())))
                .collect())
        };
        let a = poly(5, 2, height, &coefficients[..3]);
        let b = poly(7, 3, height / 2, &coefficients[3..]);
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        check(&f, expected)?;
    }


    #[test]
    fn dense_small_prime_factorization_matches_stored_factor_forms(
        a in prop::collection::vec(-8i16..9, 14),
        b in prop::collection::vec(-8i16..9, 15),
    ) {
        let k = &Dom::ZZ;
        // Monic dense factors are Eisenstein at 2 and 3; their mod-2 and
        // mod-3 reductions can be unusable, so exercise later primes too.
        let eisenstein = |cs: Vec<i16>, p| Dmp::L(
            std::iter::once(k.one())
                .chain(cs.into_iter().map(|c| Coef::Int(BigInt::from(p * c))))
                .chain(std::iter::once(Coef::Int(BigInt::from(p))))
                .collect()
        );
        let (a, b) = (eisenstein(a, 2), eisenstein(b, 3));
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        check(&f, expected)?;
    }


    #[test]
    fn low_precision_factorization_matches_eisenstein_references(
        a_coeff in -7i16..8, b_coeff in -7i16..8, shift in 0u32..71,
    ) {
        let k = &Dom::ZZ;
        // Stored irreducible forms: x^8 + A*x^3 + 2 and x^10 + B*x^4 + 3.
        // Eisenstein at 2 and 3 respectively, including wide coefficients.
        let a = sample(0, &[(8, 0, 0, 1), (3, 0, 0, 2*a_coeff), (0, 0, 0, 2)], 0);
        let mut b = sample(0, &[(10, 0, 0, 1), (0, 0, 0, 3)], 0).into_leaf();
        b[6] = Coef::Int(BigInt::from(3*b_coeff) << shift);
        let b = Dmp::L(b);
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        check(&f, expected)?;
    }

    #[test]
    fn repeated_factors_get_their_multiplicities(
        a_coeff in -7i16..8, b_coeff in -7i16..8, i in 1u32..4, j in 1u32..4,
    ) {
        let k = &Dom::ZZ;
        // Irreducible (Eisenstein) x^3 + 2A*x + 2 and x^4 + 3B*x + 3, as
        // the factors of a^i * b^j.
        let a = sample(0, &[(3, 0, 0, 1), (1, 0, 0, 2*a_coeff), (0, 0, 0, 2)], 0);
        let b = sample(0, &[(4, 0, 0, 1), (1, 0, 0, 3*b_coeff), (0, 0, 0, 3)], 0);
        let mut f = Dmp::L(vec![k.one()]);
        for _ in 0..i {
            f = dmp_mul(&f, &a, 0, k);
        }
        for _ in 0..j {
            f = dmp_mul(&f, &b, 0, k);
        }
        let expected = (k.one(), vec![(a, i as usize), (b, j as usize)]);
        check(&f, expected)?;
    }
}
