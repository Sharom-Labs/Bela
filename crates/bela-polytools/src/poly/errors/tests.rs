use super::*;

#[test]
fn base_polynomial_errors_keep_their_type() {
    crate::test_support::install_subsystems();
    for error in [
        PolyError::PolynomialDivisionFailed,
        PolyError::ExactQuotientFailed,
        PolyError::NotInvertible,
        PolyError::NotReversible,
        PolyError::Domain("not a field".into()),
        PolyError::Other("GeneratorsError: overlapping generators".into()),
        PolyError::HeuristicGCDFailed,
        PolyError::EvaluationFailed,
        PolyError::ExtraneousFactors,
    ] {
        let Error::Polynomial(message) = poly_err(error) else {
            panic!("lost polynomial exception type");
        };
        assert!(!is_polynomial_error(&message), "{message}");
    }
}

#[test]
fn scalar_errors_keep_their_type() {
    crate::test_support::install_subsystems();
    assert!(matches!(
        poly_err(PolyError::Value("bad value".into())),
        Error::InvalidArgument(_)
    ));
    assert!(matches!(
        poly_err(PolyError::NotImplemented("unknown".into())),
        Error::NotImplemented(_)
    ));
    assert!(matches!(
        poly_err(PolyError::ZeroDivision),
        Error::ZeroDivision(_)
    ));
}
