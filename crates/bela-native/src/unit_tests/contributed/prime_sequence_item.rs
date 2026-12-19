use super::prime_fixture::{call, integer, range};
use crate::Value;

#[test]
fn test_prime_sequence_item() {
    let p = range(14, 24);
    let get = |i| call("PrimeSequence.__getitem__", vec![p.clone(), Value::int(i)]);
    assert_eq!(integer(get(-1).unwrap()), 23);
    assert_eq!(integer(get(0).unwrap()), 17);
    assert_eq!(
        crate::exception_class(&get(3).unwrap_err()),
        Some("IndexError")
    );
}
