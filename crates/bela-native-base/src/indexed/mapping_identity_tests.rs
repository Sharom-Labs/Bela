use super::*;
use crate::NativeHost;

#[test]
fn snapshot_mapping_checks_retained_identity_before_equality() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let class = Value::Class("list".into());
    assert!(c.host.same_object(&class, &class));
    let mapping = Value::Dict(vec![(class.clone(), Value::int(7))]);
    assert_eq!(item(&c, &mapping, &class).unwrap().py_str().unwrap(), "7");
}

#[test]
fn snapshot_mapping_preserves_nonidentical_numeric_key_equality() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let mapping = Value::Dict(vec![(Value::int(2), Value::str("two"))]);
    assert_eq!(
        item(&c, &mapping, &Value::Float(2.0))
            .unwrap()
            .py_str()
            .unwrap(),
        "two"
    );
}
