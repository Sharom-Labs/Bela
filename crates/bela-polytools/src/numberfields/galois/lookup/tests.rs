use super::*;
use bela_polys::domain::{Coef, Dom};
#[test]
fn domain_evaluator_agrees_with_integer_kernel_and_ignores_leading_coefficient() {
    crate::test_support::install_subsystems();
    for (n, number) in [(4, 0), (4, 1), (5, 1), (6, 1), (6, 2)] {
        let t: Vec<num_bigint::BigInt> = (0..=n).map(|i| (i as i64 - 3).into()).collect();
        let coeffs: Vec<_> = t.iter().cloned().map(Coef::Int).collect();
        let expected = super::super::resolvent_by_lookup(&t, number).unwrap();
        let actual = evaluate(&coeffs, number, &Dom::ZZ).unwrap();
        assert_eq!(
            actual,
            expected[1..]
                .iter()
                .cloned()
                .map(Coef::Int)
                .collect::<Vec<_>>()
        );
        let mut scaled = coeffs;
        scaled[0] = Dom::ZZ.from_int(23);
        assert_eq!(evaluate(&scaled, number, &Dom::ZZ).unwrap(), actual);
    }
    let t: Vec<num_bigint::BigInt> = (0..7)
        .map(|i| num_bigint::BigInt::from(2).pow(80 + i))
        .collect();
    let coefficients: Vec<_> = t.iter().cloned().map(Coef::Int).collect();
    for number in [1, 2] {
        let expected = super::super::resolvent_by_lookup(&t, number).unwrap();
        assert_eq!(
            evaluate(&coefficients, number, &Dom::ZZ).unwrap(),
            expected[1..]
                .iter()
                .cloned()
                .map(Coef::Int)
                .collect::<Vec<_>>()
        );
    }
    assert!(evaluate(&[], 0, &Dom::ZZ).is_none());
    assert!(evaluate(&vec![Dom::ZZ.one(); 4], 0, &Dom::ZZ).is_none());
}
