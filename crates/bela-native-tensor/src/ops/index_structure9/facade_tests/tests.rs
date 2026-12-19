use super::*;
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    op.run(
        c,
        &crate::bind(op, args, std::iter::empty::<(&str, Value)>())?,
    )
}
#[test]
fn native_indices_closure_and_canonicalization() {
    let core = bela_core::Context::global();
    let c = Ctx::new(core, &crate::NativeHost);
    let typ = tens::index::index_type(
        core,
        &core.symbol("Lorentz"),
        Some(core.symbol("L")),
        Some(core.integer(3)),
        None,
        core.one(),
        core.symbol("metric"),
    )
    .unwrap();
    let other_type = tens::index::index_type(
        core,
        &core.symbol("Lorentz"),
        Some(core.symbol("L")),
        Some(core.integer(4)),
        None,
        core.one(),
        core.symbol("metric"),
    )
    .unwrap();
    let z = Value::Expr(tens::new_index(core, "z", &typ, true));
    let a = Value::Expr(tens::new_index(core, "a", &other_type, true));
    assert!(!sort::less(&c, &z, &a).unwrap());
    assert!(!sort::less(&c, &a, &z).unwrap());
    let m0 = tens::new_index(core, "m0", &typ, true);
    let m1 = tens::new_index(core, "m1", &typ, true);
    let obj = run(
        &c,
        &INDEXSTRUCTURE_FROM_INDICES,
        vec![
            Value::Expr(m0),
            Value::Expr(m1.clone()),
            Value::Expr(tens::neg(&m1)),
        ],
    )
    .unwrap();
    let indices = attr::call(&c, &obj, "get_indices", vec![]).unwrap();
    assert_eq!(values(&c, &indices).unwrap().len(), 3);
    let canonical = attr::call(&c, &obj, "indices_canon_args", vec![]).unwrap();
    assert_eq!(
        values(&c, &at(&c, &canonical, 1).unwrap()).unwrap().len(),
        1
    );
    let generator = run(
        &c,
        &INDEXSTRUCTURE_GET_GENERATOR_FOR_DUMMY_INDICES,
        vec![Value::Shared(list::new(vec![]).object())],
    )
    .unwrap();
    assert_eq!(
        call_function(&c, &generator, vec![Value::Expr(typ.clone())])
            .unwrap()
            .py_repr()
            .unwrap(),
        "'L_0'"
    );
    assert_eq!(
        call_function(&c, &generator, vec![Value::Expr(typ)])
            .unwrap()
            .py_repr()
            .unwrap(),
        "'L_1'"
    );
}
