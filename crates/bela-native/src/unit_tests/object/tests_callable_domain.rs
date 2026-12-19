//! MatrixCache fixture exercises generic callable dispatch with all owners linked.
use crate::Value;
use crate::object::callable::call;

#[test]
fn unbound_registered_class_function_without_a_runtime() {
    let c = crate::protocols::native_ctx();
    let spec = &crate::ops::matrix_cache9::CLASS;
    let class = Value::ClassIdentity(spec.identity());
    let object = crate::object::instance::new(spec, spec.identity());
    let object = Value::Shared(object.object());
    let function = crate::object::attr::get(&c, &class, "__init__").unwrap();
    assert!(matches!(function, Value::Builtin("MatrixCache.__init__")));
    call(
        &c,
        &function,
        std::slice::from_ref(&object),
        &[("dtype".into(), Value::str("custom"))],
    )
    .expect("a table function is callable")
    .unwrap();
    assert_eq!(
        crate::object::attr::get(&c, &object, "dtype")
            .unwrap()
            .py_repr()
            .unwrap(),
        "'custom'"
    );
}
