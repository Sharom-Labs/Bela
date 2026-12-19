use super::*;
fn scalar(a: f64, b: f64) -> f64 {
    match power(a, b).unwrap() {
        Output::Float(n) => n,
        Output::Complex(_) => panic!("expected float"),
    }
}
#[test]
fn special_case_order_and_signed_zeros() {
    assert_eq!(scalar(f64::NAN, 0.0), 1.0);
    assert_eq!(scalar(1.0, f64::NAN), 1.0);
    assert_eq!(scalar(-1.0, f64::INFINITY), 1.0);
    assert_eq!(scalar(-1.0, f64::NEG_INFINITY), 1.0);
    assert_eq!(scalar(-0.0, 3.0).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(scalar(-0.0, 2.0).to_bits(), 0);
    assert_eq!(scalar(-0.0, 0.5).to_bits(), 0);
    assert_eq!(
        scalar(f64::NEG_INFINITY, -3.0).to_bits(),
        (-0.0_f64).to_bits()
    );
    assert_eq!(scalar(f64::NEG_INFINITY, 0.5), f64::INFINITY);
    assert_eq!(scalar(0.0, f64::NEG_INFINITY), f64::INFINITY);
    assert!(matches!(power(0.0, -1.0), Err(Error::ZeroDivision(_))));
    let nan = f64::from_bits(0xfff8000000000042);
    assert_eq!(scalar(nan, 2.0).to_bits(), nan.to_bits());
    assert_eq!(scalar(2.0, nan).to_bits(), nan.to_bits());
}
#[test]
fn complex_promotion_overflow_underflow_and_large_integer_parity() {
    assert!(
        matches!(power(-2.0, 0.5).unwrap(), Output::Complex(n) if n.im > 1.4 && n.re.abs() < 1e-15)
    );
    assert!(matches!(power(f64::MAX, 2.0), Err(Error::Overflow(_))));
    assert_eq!(scalar(2.0, -1074.0).to_bits(), 1);
    assert_eq!(scalar(2.0, -1075.0).to_bits(), 0);
    assert_eq!(scalar(-2.0, -1075.0).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(scalar(-1.0, (1u64 << 53) as f64), 1.0);
    assert_eq!(scalar(-1.0, ((1u64 << 53) - 1) as f64), -1.0);
}
