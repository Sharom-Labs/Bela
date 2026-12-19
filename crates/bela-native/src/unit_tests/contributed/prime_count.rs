use super::prime_fixture::{call, integer};
use crate::Value;
use bela_core::Context;

#[test]
fn test_prime_count() {
    assert_eq!(
        integer(call("prime_count", vec![Value::int(10_000_000_000)]).unwrap()),
        455052511
    );
    let too_large = Context::global().pow_(
        &Context::global().integer(2),
        &Context::global().integer(64),
    );
    let error = call("prime_count", vec![Value::Expr(too_large)]).unwrap_err();
    assert_eq!(crate::exception_class(&error), Some("OverflowError"));
}
