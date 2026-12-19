use super::prime_fixture::{call, integer};
use crate::Value;

#[test]
fn test_nth_prime() {
    assert_eq!(
        integer(call("nth_prime", vec![Value::int(100_000)]).unwrap()),
        1299709
    );
    assert!(call("nth_prime", vec![Value::int(0)]).is_err());
}
