use super::*;
#[test]
fn empty_factory_without_numpy_or_a_python_runtime() {
    let c = crate::protocols::native_ctx();
    let cls = CLASS.identity();
    let dist = Value::Shared(crate::object::instance::new(&CLASS, cls.clone()).object());
    for (dist, name) in [
        (dist, "SampleMatrixNumpy"),
        (Value::None, "NoneType"),
        (Value::int(7), "int"),
        (Value::str("x"), "str"),
        (Value::List(vec![]), "list"),
        (
            Value::Shared(dict::new(dict::Flavor::OrderedDict).object()),
            "OrderedDict",
        ),
        (
            Value::Shared(dict::new(dict::Flavor::DefaultDict).object()),
            "defaultdict",
        ),
        (Value::Expr(c.core.symbol("x")), "Symbol"),
        (Value::ClassIdentity(cls.clone()), "type"),
    ] {
        let actual_class = attr::get(&c, &dist, "__class__").unwrap();
        assert_eq!(
            attr::get(&c, &actual_class, "__name__")
                .unwrap()
                .py_repr()
                .unwrap(),
            format!("'{name}'")
        );
        let result =
            crate::class_identity::Identity::construct(&cls, &c, &[dist, Value::None], &[])
                .unwrap();
        assert!(matches!(result, Value::None));
    }
}
