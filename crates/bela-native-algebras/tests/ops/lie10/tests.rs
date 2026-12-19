use super::*;
#[test]
fn native_text_and_bytes_follow_the_shrinking_list() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    for (input, expected) in [
        (Value::str("aabb"), vec![Value::str("b"), Value::str("b")]),
        (Value::str("λλ"), vec![]),
        (
            Value::Bytes(std::sync::Arc::from([1u8, 1, 2, 2])),
            vec![Value::int(2), Value::int(2)],
        ),
    ] {
        let Value::List(actual) = delete_doubles(&c, &input).unwrap() else {
            panic!("list result")
        };
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().zip(expected.iter()) {
            assert!(crate::native_eq(actual, expected));
        }
    }
}
