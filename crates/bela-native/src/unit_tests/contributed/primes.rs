use super::prime_fixture::{call, pull};
use crate::Value;

#[test]
fn test_primes() {
    let range = call("primes", vec![Value::int(6)]).unwrap();
    let it = call("PrimeSequence.__iter__", vec![range]).unwrap();
    assert_eq!(pull(&it), Some(2));
    assert_eq!(pull(&it), Some(3));
    assert_eq!(pull(&it), Some(5));
    assert_eq!(pull(&it), None);
}
