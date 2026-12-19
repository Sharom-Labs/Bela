use super::*;

#[test]
fn rounded_integer_order_matches_mpmath_zero_denominator() {
    let _g = PrecGuard::new();
    set_prec(14);
    let n = V::Z("18446744073709551617".parse().unwrap());
    let result = bessely(&n, &V::int(1));
    assert!(
        matches!(
            result,
            Err(super::super::ctx::Er::Mp(crate::MpError::ZeroDivision))
        ),
        "{result:?}"
    );
}
