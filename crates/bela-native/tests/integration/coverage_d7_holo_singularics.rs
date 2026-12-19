//! Holonomic condition kinds are inspected without a Python runtime.
use bela_core::Context;
use bela_native::object::{attr, base, dict, list};
use bela_native::{Ctx, NativeHost, Result, Value};

#[test]
fn native_condition_kinds_include_empty_mutable_containers() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let op = bela_native::find("HolonomicFunction.is_singularics").unwrap();
    let receiver = base::construct(
        &c,
        &Value::ClassIdentity(bela_native::ops::cnf_object::CNF.identity()),
        vec![],
        vec![],
    )?;
    let dictionary = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let sequence = Value::Shared(list::new(vec![]).object());
    for (value, expected) in [
        (dictionary, Some(true)),
        (sequence, Some(false)),
        (Value::None, None),
        (Value::Tuple(vec![]), None),
        (Value::str("list"), None),
        (Value::Dict(vec![]), Some(true)),
        (Value::List(vec![]), Some(false)),
    ] {
        attr::set(&c, &receiver, "y0", value)?;
        let actual = op.run(
            &c,
            &bela_native::bind(op, vec![receiver.clone()], Vec::<(String, Value)>::new())?,
        )?;
        assert!(match (actual, expected) {
            (Value::Bool(a), Some(b)) => a == b,
            (Value::None, None) => true,
            _ => false,
        });
    }
    Ok(())
}

#[test]
fn native_missing_attribute_is_not_replaced_by_a_default() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let op = bela_native::find("HolonomicFunction.is_singularics").unwrap();
    let error = op
        .run(
            &c,
            &bela_native::bind(op, vec![Value::None], Vec::<(String, Value)>::new())?,
        )
        .unwrap_err();
    assert_eq!(
        bela_native::error::exception_class(&error),
        Some("AttributeError")
    );
    assert_eq!(
        bela_native::error::error_message(&error),
        "'NoneType' object has no attribute 'y0'"
    );
    Ok(())
}
