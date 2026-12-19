use super::prime_fixture::{call, pull, range};

#[test]
fn test_prime_sequence_iter() {
    let p = range(10, 20);
    let left = call("PrimeSequence.__iter__", vec![p.clone()]).unwrap();
    let right = call("PrimeSequence.__iter__", vec![p]).unwrap();
    assert_eq!(pull(&left), Some(11));
    assert_eq!(pull(&left), Some(13));
    assert_eq!(pull(&right), Some(11));
}
