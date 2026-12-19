#[test]
fn noncallable_metadata_is_typeerror_not_missing_kernel() {
    use crate::{Host, NativeError, NativeHost, Value};
    for (value, name) in [
        (Value::None, "NoneType"),
        (Value::int(1), "int"),
        (Value::str("x"), "str"),
    ] {
        let error = NativeHost.call(&value, vec![]).unwrap_err();
        assert!(
            matches!(error, NativeError::Core(bela_core::Error::Type(ref m)) if m == &format!("'{name}' object is not callable"))
        );
    }
    let error = NativeHost
        .call(&Value::Class("UnregisteredCallable".into()), vec![])
        .unwrap_err();
    assert!(matches!(
        error,
        NativeError::Core(bela_core::Error::Unsupported(_))
    ));
}
