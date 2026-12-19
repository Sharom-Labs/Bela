use super::*;
#[test]
fn quotient_correction_signed_zero_and_zero_errors() {
    let Output::Pair(q, r) = binary(Operation::Divmod, 0.7, 0.1).unwrap() else {
        panic!("pair")
    };
    assert_eq!(q, 6.0);
    assert!(r > 0.0 && r < 0.1);
    let Output::Pair(q, r) = binary(Operation::Divmod, 0.0, -2.0).unwrap() else {
        panic!("pair")
    };
    assert_eq!(q.to_bits(), (-0.0f64).to_bits());
    assert_eq!(r.to_bits(), (-0.0f64).to_bits());
    for op in [
        Operation::TrueDiv,
        Operation::FloorDiv,
        Operation::Mod,
        Operation::Divmod,
    ] {
        assert!(matches!(binary(op, 1.0, -0.0), Err(Error::ZeroDivision(_))));
    }
}
#[test]
fn large_integer_comparison_does_not_narrow_or_overflow() {
    let n = BigInt::from(1) << 53;
    assert_eq!(
        compare_integer((1u64 << 53) as f64, &(&n + 1)),
        Some(Ordering::Less)
    );
    assert_eq!(
        compare_integer((1u64 << 53) as f64, &n),
        Some(Ordering::Equal)
    );
    let huge = BigInt::from(1) << 2000;
    assert_eq!(
        compare_integer(f64::INFINITY, &huge),
        Some(Ordering::Greater)
    );
    assert_eq!(compare_integer(f64::NAN, &huge), None);
    assert!(matches!(from_integer(&huge), Err(Error::Overflow(_))));
}
