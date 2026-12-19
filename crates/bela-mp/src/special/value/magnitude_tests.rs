use super::*;

#[test]
fn magnitude_decisions_subtract_before_rounding() {
    let exponent = crate::exponent::Exponent::from(Int::from(1u8) << 4096usize);
    let a = V::R(Mpf::new(0, 1.into(), exponent.clone() + 100, 1));
    let b = V::R(Mpf::new(0, 1.into(), exponent + 40, 1));
    assert_eq!(a.magf_difference(&b), 60.0);
    assert!(!a.mag_le_shifted(&b, 59));
    assert!(a.mag_le_shifted(&b, 60));
    assert!(a.mag_le_shifted(&b, 61));
}

#[test]
fn magnitude_comparisons_preserve_nonfinite_semantics() {
    let zero = V::zero();
    let inf = V::inf();
    let nan = V::R(Mpf::nan());
    assert!(zero.mag_le_shifted(&zero, -53));
    assert!(inf.mag_le_shifted(&inf, -53));
    assert!(!nan.mag_le_shifted(&inf, 0));
    assert!(!zero.mag_le_shifted(&nan, 0));
    assert!(inf.magf_difference(&inf).is_nan());
    assert!(zero.magf_difference(&zero).is_nan());
}
