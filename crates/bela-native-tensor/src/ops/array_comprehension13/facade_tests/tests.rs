use super::*;
#[test]
fn native_constructor_keeps_nonbasic_function_values() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let i = Value::Expr(core.symbol("i"));
    let original = crate::object::list::new(vec![Value::int(1), Value::None]);
    for function in [Value::None, Value::Shared(original.clone().object())] {
        let bound = crate::bind(
            &ARRAYCOMPREHENSION_DUNDER_NEW,
            vec![
                Value::ClassIdentity(CLASS.identity()),
                function,
                Value::Tuple(vec![i.clone(), Value::int(1), Value::int(2)]),
            ],
            std::iter::empty::<(&str, Value)>(),
        )
        .unwrap();
        let obj = ARRAYCOMPREHENSION_DUNDER_NEW.run(&c, &bound).unwrap();
        let value = attr::get(&c, &obj, "function").unwrap();
        if let Value::Shared(list) = value {
            assert!(!list.is(&original.object()));
            assert_eq!(
                crate::object::repr::of(&c, &Value::Shared(list)).unwrap(),
                "[1, None]"
            );
        } else {
            assert!(matches!(value, Value::None));
        }
    }
}
#[test]
fn native_constructor_state_and_expansion() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let i = Value::Expr(core.symbol("i"));
    let cls = Value::ClassIdentity(CLASS.identity());
    let bound = crate::bind(
        &ARRAYCOMPREHENSION_DUNDER_NEW,
        vec![
            cls,
            i.clone(),
            Value::Tuple(vec![i, Value::int(1), Value::int(2)]),
        ],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    let obj = ARRAYCOMPREHENSION_DUNDER_NEW.run(&c, &bound).unwrap();
    assert_eq!(
        crate::object::repr::of(&c, &attr::get(&c, &obj, "shape").unwrap()).unwrap(),
        "(2,)"
    );
    let value = attr::call(&c, &obj, "_expand_array", vec![]).unwrap();
    assert_eq!(crate::object::repr::of(&c, &value).unwrap(), "[1, 2]");
}
