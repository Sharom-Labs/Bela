use super::*;
use bela_polys::rings::{Gen, PolyRing};

#[test]
fn fuzz_series_indices_return_errors_without_panicking() {
    crate::test_support::install_subsystems();
    let ring = PolyRing::new(vec![Gen::named("x"), Gen::named("y")], Dom::QQ);
    let one = SPoly::one(&ring);
    let zero = SPoly::zero(&ring);
    let n = Q::from_integer(-2);
    for result in [pow_xin(&one, 2, n), mul_xin(&one, 99, n)] {
        assert!(
            matches!(result, Err(PolyError::Other(message)) if message == "IndexError: list index out of range")
        );
    }
    assert_eq!(pow_xin(&zero, 99, n).unwrap(), zero);
    assert_eq!(mul_xin(&zero, 99, n).unwrap(), zero);
}
