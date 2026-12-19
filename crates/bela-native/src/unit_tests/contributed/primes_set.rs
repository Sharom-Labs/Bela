use super::prime_fixture::call;
use crate::Value;
use bela_core::Context;

#[test]
fn test_primes_set() {
    let core = Context::global();
    let Value::Expr(set) = call("primes_set", vec![]).unwrap() else {
        panic!("expected a set")
    };
    assert!(core.set_in(&set, &core.integer(13)).unwrap());
    assert!(!core.set_in(&set, &core.integer(15)).unwrap());
}
