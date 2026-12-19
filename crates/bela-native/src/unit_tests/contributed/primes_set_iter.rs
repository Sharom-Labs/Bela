use super::prime_fixture::{call, pull};

#[test]
fn test_primes_set_iter() {
    let set = call("primes_set", vec![]).unwrap();
    let iter = call("PrimesType.__iter__", vec![set]).unwrap();
    for p in [2, 3, 5, 7, 11] {
        assert_eq!(pull(&iter), Some(p));
    }
}
