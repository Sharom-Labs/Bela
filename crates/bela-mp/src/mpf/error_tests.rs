use super::*;
use crate::exponent::Exponent;

#[test]
fn allocation_errors_survive_infallible_arithmetic_and_recover() {
    assert_eq!(take_arithmetic_error(), None);
    let enormous = Mpf::new(0, Int::from(1), Exponent::from(Int::from(10).pow(1084)), 1);
    assert!(mpf_add(&enormous, &Mpf::one(), 0, Rnd::Nearest).is_nan());
    assert!(arithmetic_error_pending());
    // A secondary numerical failure must not replace the earlier error.
    defer(MpError::Value("secondary failure"));
    assert_eq!(take_arithmetic_error(), Some(MpError::Overflow));
    assert_eq!(take_arithmetic_error(), None);
    assert_eq!(
        mpf_add(&Mpf::one(), &Mpf::one(), 53, Rnd::Nearest),
        Mpf::two()
    );
    assert!(!arithmetic_error_pending());
}
