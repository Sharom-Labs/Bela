use super::*;
#[test]
fn owned_cache_and_unavailable_optional_backends() {
    let c = crate::protocols::native_ctx();
    let cache =
        crate::class_identity::Identity::construct(&CLASS.identity(), &c, &[], &[]).unwrap();
    let symbol = Value::Expr(c.core.symbol("x"));
    attr::call(
        &c,
        &cache,
        "cache_matrix",
        vec![Value::str("x"), symbol.clone()],
    )
    .unwrap();
    let stored = attr::call(
        &c,
        &cache,
        "get_matrix",
        vec![Value::str("x"), Value::str("sympy")],
    )
    .unwrap();
    assert_eq!(stored.py_repr().unwrap(), "x");
    assert!(matches!(
        attr::call(&c, &cache, "_numpy_matrix", vec![Value::str("x"), symbol]),
        Err(crate::NativeError::Core(Error::Import(_)))
    ));
    let deep = crate::object::copy::deep(&c, &cache).unwrap();
    attr::call(
        &c,
        &cache,
        "_store_matrix",
        vec![Value::str("x"), Value::str("sympy"), Value::int(9)],
    )
    .unwrap();
    assert_eq!(
        attr::call(
            &c,
            &deep,
            "get_matrix",
            vec![Value::str("x"), Value::str("sympy")]
        )
        .unwrap()
        .py_repr()
        .unwrap(),
        "x"
    );
}
