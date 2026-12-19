use super::prime_fixture::{call, range};
use crate::Value;

#[test]
fn test_prime_sequence_bool() {
    assert!(matches!(
        call("PrimeSequence.__bool__", vec![range(14, 17)]),
        Ok(Value::Bool(false))
    ));
    assert!(matches!(
        call("PrimeSequence.__bool__", vec![range(14, 18)]),
        Ok(Value::Bool(true))
    ));
}
