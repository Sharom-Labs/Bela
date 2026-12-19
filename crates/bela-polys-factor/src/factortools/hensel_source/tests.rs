use super::*;
use num_bigint::BigInt;
#[test]
fn logarithm_errors_and_exact_large_integer_iterations() {
    for n in [
        BigInt::from(0),
        BigInt::from(-1),
        -(BigInt::from(1) << 100usize),
    ] {
        assert!(matches!(
            iterations(Precision::Integer(n)),
            Err(PolyError::Value(_))
        ));
    }
    assert_eq!(
        iterations(Precision::Integer(BigInt::from(1) << 2000)).unwrap(),
        2000
    );
    assert_eq!(
        iterations(Precision::Integer((BigInt::from(1) << 2000) + 1u8)).unwrap(),
        2000
    );
    assert_eq!(iterations(Precision::Float(1.5)).unwrap(), 1);
    assert_eq!(iterations(Precision::Float(0.125)).unwrap(), 0);
    assert!(matches!(
        iterations(Precision::Float(f64::NAN)),
        Err(PolyError::Value(_))
    ));
    assert!(matches!(
        iterations(Precision::Float(f64::INFINITY)),
        Err(PolyError::Overflow(_))
    ));
}
#[test]
fn typed_modular_split_preserves_ordinary_lifting() {
    let coefficients = |values: &[i64]| {
        values
            .iter()
            .map(|value| Dom::ZZ.from_int(*value))
            .collect::<Vec<_>>()
    };
    let f = coefficients(&[8, -24, 24, -7]);
    let factors = vec![coefficients(&[1, 2]), coefficients(&[1, 0, -2])];
    let result = super::super::dup_zz_hensel_lift(5, &f, &factors, 5).unwrap();
    assert_eq!(
        result,
        vec![coefficients(&[1, 1562]), coefficients(&[1, 1560, 783])]
    );
}
#[test]
fn typed_empty_factor_ordering_does_not_panic() {
    assert!(matches!(
        super::super::dup_zz_hensel_lift(5, &[Dom::ZZ.one()], &[], 0),
        Err(PolyError::Value(_))
    ));
    assert!(matches!(
        super::super::dup_zz_hensel_lift(5, &[Dom::ZZ.one()], &[], 1),
        Err(PolyError::Other(_))
    ));
}
