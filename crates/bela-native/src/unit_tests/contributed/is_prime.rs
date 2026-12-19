use super::prime_fixture::call;
use crate::Value;

#[test]
fn test_is_prime() {
    assert!(matches!(
        call("is_prime", vec![Value::int(97)]),
        Ok(Value::Bool(true))
    ));
    assert!(matches!(
        call("is_prime", vec![Value::int(561)]),
        Ok(Value::Bool(false))
    ));
}
