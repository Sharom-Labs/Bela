use super::*;

#[test]
fn native_root_enumeration_addition_and_empty_domain() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let root = base::construct(
        &c,
        &Value::ClassIdentity(CLASS.identity()),
        vec![Value::str("A1")],
        vec![],
    )
    .unwrap();
    let roots = attr::call(&c, &root, "all_roots", vec![]).unwrap();
    let values = crate::object::dict::of(&roots).unwrap();
    assert_eq!(crate::object::dict::len(&c, &values).unwrap(), 2);
    let row = slot::get_item(&c, &roots, &Value::int(2)).unwrap();
    assert_eq!(crate::object::repr::of(&c, &row).unwrap(), "[-1, 1]");
    let result = attr::call(
        &c,
        &root,
        "add_as_roots",
        vec![
            Value::List(vec![Value::int(1), Value::int(-1)]),
            Value::List(vec![Value::int(0), Value::int(0)]),
        ],
    )
    .unwrap();
    assert_eq!(crate::object::repr::of(&c, &result).unwrap(), "[1, -1]");
    let child = attr::get(&c, &root, "cartan_type").unwrap();
    attr::set(&c, &child, "n", Value::int(0)).unwrap();
    let error = attr::call(&c, &root, "all_roots", vec![]).unwrap_err();
    assert_eq!(crate::exception_class(&error), Some("ValueError"));
}

#[test]
fn native_factory_does_not_narrow_constructor_rank() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let n = bela_core::Integer::from(num_bigint::BigInt::from(10_u8).pow(100));
    let child = super::super::cartan_factory10::generate(
        &c,
        &Value::List(vec![Value::str("A"), Value::Int(n.clone())]),
    )
    .unwrap();
    assert!(matches!(attr::get(&c, &child, "n").unwrap(), Value::Int(actual) if actual == n));
}
