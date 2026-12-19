use super::*;

#[test]
fn retained_string_and_bytes_carriers_keep_identity() {
    for value in [
        Value::str("retained"),
        Value::Bytes(std::sync::Arc::from(&b"retained"[..])),
    ] {
        assert!(NativeHost.same_object(&value, &value.clone()));
    }
    assert!(!NativeHost.same_object(&Value::str("retained"), &Value::str("retained")));
}

#[test]
fn native_instance_type_and_primitive_integer_slot() {
    use crate::object::{builtins, instance};
    static PROBE: crate::object::class::ClassSpec = crate::object::class::ClassSpec {
        key: "sympy_bela.tests.NativeClassIdentityProbe",
        name: "NativeClassIdentityProbe",
        module: "sympy_bela.tests",
        properties: &[],
        methods: &[],
    };

    let state = instance::new(&PROBE, PROBE.identity());
    let value = Value::Shared(state.object());
    let class = NativeHost.class_of(&value).unwrap();
    assert!(NativeHost.same_object(&class, &Value::ClassIdentity(PROBE.identity())));

    let c = crate::protocols::native_ctx();
    for value in [Value::int(1), Value::Bool(true), Value::Float(1.75)] {
        let integer = builtins::call(&c, &value, "__int__", &[]).unwrap().unwrap();
        assert!(NativeHost.eq(&integer, &Value::int(1)).unwrap());
        assert!(builtins::call(&c, &value, "__int__", &[Value::int(0)]).is_err());
    }
}
