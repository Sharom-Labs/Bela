use crate::object::{attr, list};
use crate::{NativeError, Value};
use bela_core::Error;

#[test]
fn fixed_basis_tuple_level_errors_have_native_exception_classes() {
    let c = crate::protocols::native_ctx();
    let class = super::super::bosonic_basis9::FIXED_CLASS.identity();
    for (levels, expected) in [
        (vec![], "not enough arguments for format string"),
        (
            vec![Value::int(2)],
            "can't multiply sequence by non-int of type 'list'",
        ),
        (
            vec![Value::int(2), Value::int(3)],
            "not all arguments converted during string formatting",
        ),
    ] {
        let error = crate::class_identity::Identity::construct(
            &class,
            &c,
            &[Value::int(2), Value::Tuple(levels)],
            &[],
        )
        .expect_err("tuple levels must fail as in SymPy");
        assert_eq!(crate::exception_class(&error), Some("TypeError"));
        assert_eq!(crate::error_message(&error), expected);
    }
}

#[test]
fn native_list_index_uses_bounds_and_value_equality() {
    let c = crate::protocols::native_ctx();
    let list = Value::Shared(list::new(vec![Value::int(2), Value::int(4), Value::int(2)]).object());
    assert_eq!(
        attr::call(&c, &list, "index", vec![Value::int(2)])
            .unwrap()
            .py_repr()
            .unwrap(),
        "0"
    );
    assert_eq!(
        attr::call(&c, &list, "index", vec![Value::int(2), Value::int(-1)])
            .unwrap()
            .py_repr()
            .unwrap(),
        "2"
    );
    match attr::call(&c, &list, "index", vec![Value::int(8)]) {
        Err(NativeError::Core(Error::InvalidArgument(message))) => {
            assert_eq!(message, "list.index(x): x not in list")
        }
        _ => panic!("expected ValueError"),
    }
}
