use super::*;

#[test]
fn exact_limiter_preserves_sign_and_small_denominators() {
    for sign in [-1, 1] {
        assert_eq!(
            limit_denominator(
                &BigInt::from(sign * 355),
                &BigInt::from(113),
                &BigInt::from(10)
            ),
            (BigInt::from(sign * 22), BigInt::from(7)),
        );
        assert_eq!(
            limit_denominator(&BigInt::from(sign * 3), &BigInt::from(7), &BigInt::from(10)),
            (BigInt::from(sign * 3), BigInt::from(7)),
        );
    }
}
