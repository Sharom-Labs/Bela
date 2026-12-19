use std::sync::Arc;
use bela_native_base::Value;
use bela_native_ntheory_support::sieve;

#[test]
fn owner_sieve_keeps_the_original_arc_and_optional_builtin_name() {
    let state = Arc::new(sieve::SieveValue::new(1000));
    let value = sieve::value(state.clone());
    let retained = sieve::share(&value).unwrap();
    assert!(Arc::ptr_eq(&state, &retained));
    assert_eq!(value.builtin_type_name(), None);
    assert_eq!(value.py_repr().unwrap(), state.repr().unwrap());
    let Value::Payload(payload) = &value else {
        panic!("owned sieve payload")
    };
    assert_eq!((payload.descriptor().spec().protocols.c_kind)(payload), 18);
    assert_eq!((payload.descriptor().spec().legacy_expr)(payload), None);
}
