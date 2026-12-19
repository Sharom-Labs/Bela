use super::*;

#[test]
fn gamma_propagates_integer_materialization_failure() {
    // `1 << (2**63 + 9)`: OverflowError on 3.14, MemoryError before.
    let exponent = crate::exponent::Exponent::from(i64::MAX) + 10;
    let positive = Mpf::new(0, int(1), exponent.clone(), 1);
    for typ in [0, 1, 2] {
        assert!(matches!(
            mpf_gamma_type(&positive, 53, ROUND_FAST, typ),
            Err(MpError::ShiftOverflow)
        ));
    }
    // Log gamma's large-positive shortcut precedes integer conversion.
    assert!(mpf_gamma_type(&positive, 53, ROUND_FAST, 3).is_ok());
    let negative = Mpf::new(1, int(1), exponent, 1);
    assert_eq!(
        mpf_gamma_type(&negative, 53, ROUND_FAST, 2).unwrap(),
        Mpf::zero()
    );
}
