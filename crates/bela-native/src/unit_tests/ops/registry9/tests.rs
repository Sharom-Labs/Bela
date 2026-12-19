use super::*;

fn call(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Result<Value> {
    let args = crate::bind(op, values, std::iter::empty::<(&str, Value)>())?;
    op.run(c, &args)
}

#[test]
fn native_instances_share_class_state_and_exact_type_errors() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let class = Value::ClassIdentity(REGISTRY.identity());
    let a = base::construct(&c, &class, vec![], vec![]).unwrap();
    let b = base::construct(&c, &class, vec![], vec![]).unwrap();
    let field = Value::str("_r9_rust_registry_state");
    let value = Value::Shared(crate::object::list::new(vec![Value::int(1)]).object());
    call(
        &c,
        &REGISTRY_SETATTR,
        vec![a.clone(), field.clone(), value.clone()],
    )
    .unwrap();
    assert!(c.host.same_object(
        &attr::get(&c, &b, "_r9_rust_registry_state").unwrap(),
        &value
    ));
    call(&c, &REGISTRY_DELATTR, vec![b, field]).unwrap();
    assert!(attr::get(&c, &a, "_r9_rust_registry_state").is_err());
    let error = call(
        &c,
        &REGISTRY_SETATTR,
        vec![a.clone(), Value::int(1), Value::None],
    )
    .unwrap_err();
    assert_eq!(
        crate::error_message(&error),
        "attribute name must be string, not 'int'"
    );
    let error = call(
        &c,
        &REGISTRY_SETATTR,
        vec![a, Value::str("__dict__"), Value::None],
    )
    .unwrap_err();
    assert_eq!(
        crate::error_message(&error),
        "attribute '__dict__' of 'type' objects is not writable"
    );
}
