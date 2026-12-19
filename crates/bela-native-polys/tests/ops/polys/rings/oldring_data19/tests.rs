use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{NativeHost, bind::bind};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

#[test]
fn canonical_class_constructor_and_methods_use_the_shared_table() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let cls = Value::Class("DMP".into());
    let values = Value::List(vec![Value::Int(1.into()), Value::Int(2.into())]);
    let value = base::construct(
        &c,
        &cls,
        vec![values.clone(), Value::Domain(Dom::ZZ)],
        vec![],
    )
    .unwrap();
    assert_eq!(c.host.repr(&value).unwrap(), "DMP_Python([1, 2], ZZ)");
    let value = attr::call(
        &c,
        &cls,
        "new",
        vec![values, Value::Domain(Dom::ZZ), Value::Int(0.into())],
    )
    .unwrap();
    assert_eq!(c.host.repr(&value).unwrap(), "DMP_Python([1, 2], ZZ)");
    let value = attr::call(
        &c,
        &cls,
        "one",
        vec![Value::Int(0.into()), Value::Domain(Dom::ZZ)],
    )
    .unwrap();
    assert_eq!(c.host.repr(&value).unwrap(), "DMP_Python([1], ZZ)");
}

#[test]
fn constructor_rejects_nonlist_with_explicit_level() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let op = &DMP_DUNDER_NEW;
    let args = bind::<String>(
        op,
        vec![
            Value::Class("DMP".into()),
            Value::Int(3.into()),
            Value::Domain(Dom::ZZ),
            Value::Int(0.into()),
        ],
        vec![],
    )
    .unwrap();
    let error = op.run(&c, &args).unwrap_err();
    assert_eq!(crate::exception_class(&error), Some("CoercionFailed"));
    assert_eq!(error.to_string(), "expected list, got <class 'int'>");
}
