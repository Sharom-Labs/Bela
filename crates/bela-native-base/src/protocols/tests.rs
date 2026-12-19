use crate::shared::Shared;
use crate::{Host, NativeHost, Value};

#[test]
fn payloads_without_a_table_keep_legacy_behaviour() {
    let plain = Shared::new("counter", 0_usize);
    assert!(plain.object().protocols().is_none());
    let value = Value::Shared(plain.object());
    assert_eq!(value.py_repr().unwrap(), "<shared counter>");
    assert!(NativeHost.sequence_len(&value).is_err());
}

static FAILING: super::Protocols = super::Protocols {
    name: "test_failing",
    repr: Some(|_, _| Err(bela_core::Error::Runtime("repr failed".into()).into())),
    ..super::Protocols::EMPTY
};

#[test]
fn a_present_field_is_authoritative_and_an_absent_one_falls_back() {
    // A present field's error propagates; the legacy arm is not retried.
    let failing = Shared::with_protocols("counter", &FAILING, 0_usize);
    let value = Value::Shared(failing.object());
    assert!(matches!(
        value.py_repr(),
        Err(crate::NativeError::Core(bela_core::Error::Runtime(ref m))) if m == "repr failed"
    ));
    // An absent field (len) keeps the legacy behaviour: no len().
    let err = NativeHost.sequence_len(&value).err().unwrap();
    assert!(matches!(
        err,
        crate::NativeError::Core(bela_core::Error::Type(ref m))
            if m == "object of type 'counter' has no len()"
    ));
    // Projection and kind name are untouched by the table.
    assert!(value.to_expr().is_none());
    assert_eq!(value.builtin_type_name(), Some("counter"));
}
