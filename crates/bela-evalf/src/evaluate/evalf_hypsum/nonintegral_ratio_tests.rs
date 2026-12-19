use super::*;

#[test]
fn scale_before_truncation_preserves_fractional_coefficients() {
    let integer = |v| BigRational::from_integer(BigInt::from(v));
    let fraction = |a, b| BigRational::new(BigInt::from(a), BigInt::from(b));
    assert_eq!(
        advance_fixed(&100.into(), &fraction(19, 10), &integer(2)),
        95.into()
    );
    assert_eq!(
        advance_fixed(&100.into(), &integer(1), &fraction(3, 2)),
        66.into()
    );
    assert_eq!(
        advance_fixed(&5.into(), &fraction(-3, 2), &integer(1)),
        (-8).into()
    );
    let huge = BigInt::one() << 512usize;
    assert_eq!(
        advance_fixed(&huge, &fraction(19, 10), &fraction(3, 2)),
        (&huge * BigInt::from(19)).div_floor(&BigInt::from(15)),
    );
}
