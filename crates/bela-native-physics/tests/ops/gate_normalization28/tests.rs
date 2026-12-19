use super::*;
use crate::object::{attr, list};

#[test]
fn native_module_flag_retains_mutable_owner() {
    let c = crate::protocols::native_ctx();
    let flag = Value::Shared(list::new(Vec::new()).object());
    let args = crate::bind::<String>(&NORMALIZED, vec![flag.clone()], vec![]).unwrap();
    NORMALIZED.run(&c, &args).unwrap();
    assert!(!gate::normalization_enabled().unwrap());
    attr::call(&c, &flag, "append", vec![Value::Bool(true)]).unwrap();
    assert!(gate::normalization_enabled().unwrap());
    let args = crate::bind::<String>(&NORMALIZED, vec![Value::Bool(true)], vec![]).unwrap();
    NORMALIZED.run(&c, &args).unwrap();
}

#[test]
fn protocol_hook_errors_retain_native_payloads() {
    let key = Value::Tuple(vec![Value::int(3)]);
    let original = crate::NativeError::Key {
        key,
        message: "(3,)".into(),
    };
    let recovered = crate::NativeError::from(original.into_core());
    assert_eq!(crate::exception_class(&recovered), Some("KeyError"));
    assert!(matches!(recovered, crate::NativeError::Key { .. }));
}
