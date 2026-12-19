use super::op_native_function_support::{apply, context};

#[test]
fn test_native_gamma_function() {
    let c = context();
    assert_eq!(apply("gamma_function", &[c.integer(5)]), c.integer(24));
}

#[test]
fn test_native_beta_function() {
    let c = context();
    assert_eq!(
        apply("beta_function", &[c.integer(2), c.integer(3)]),
        c.rational(1, 12).unwrap()
    );
}

#[test]
fn test_native_zeta_function() {
    let c = context();
    assert_eq!(
        apply("zeta_function", &[c.zero()]),
        c.rational(-1, 2).unwrap()
    );
}
