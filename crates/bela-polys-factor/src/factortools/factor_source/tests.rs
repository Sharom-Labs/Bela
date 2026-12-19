use super::*;
use crate::ff::FFDom;
use std::sync::Arc;
#[test]
fn cyclotomic_candidates_work_in_each_supported_coefficient_domain() {
    for k in [
        Dom::ZZ,
        Dom::QQ,
        Dom::FF(Arc::new(FFDom::new(11.into(), true))),
    ] {
        let f = [1, 0, -1].map(|n| k.from_int(n));
        let factors = super::super::dup_zz_cyclotomic_factor_in(&f, &k)
            .unwrap()
            .unwrap();
        assert_eq!(factors.len(), 2);
        let product = factors.iter().fold(vec![k.one()], |product, factor| {
            crate::densearith::dup_mul(&product, factor, &k)
        });
        assert_eq!(product, f);
        let result = super::super::dup_trial_division(&f, &factors, &k).unwrap();
        assert!(result.iter().all(|(_, multiplicity)| *multiplicity == 1));
    }
}
#[test]
fn content_integer_conversion_truncates_rationals_and_keeps_residues() {
    for (numerator, expected) in [(3, 1), (-3, -1)] {
        assert_eq!(
            content_integer(Coef::Rat(num_rational::BigRational::new(
                numerator.into(),
                2.into()
            ))),
            BigInt::from(expected)
        );
    }
    assert_eq!(content_integer(Coef::Mod(10.into())), BigInt::from(10));
}
#[test]
fn modular_source_dtype_includes_symmetry_and_modulus() {
    assert_eq!(
        FFDom::new(11.into(), true).source_dtype_name(),
        "SymmetricModularIntegerMod11"
    );
    assert_eq!(
        FFDom::new(11.into(), false).source_dtype_name(),
        "ModularIntegerMod11"
    );
}
#[test]
fn cyclotomic_membership_is_checked_after_modular_reduction() {
    let k = Dom::FF(Arc::new(FFDom::new(2.into(), true)));
    let f = [k.one(), k.one()];
    // Phi_1 and Phi_2 coincide over GF(2). The inherited candidate
    // subtraction is empty; the entry point's degree assertion must
    // remain observable rather than inventing a factorization.
    assert_eq!(
        super::super::dup_zz_cyclotomic_factor_in(&f, &k).unwrap(),
        Some(vec![])
    );
}
