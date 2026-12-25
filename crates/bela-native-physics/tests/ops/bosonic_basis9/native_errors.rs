use super::*;
#[test]
fn tuple_formatting_and_negative_big_ranges() {
    let c = crate::protocols::native_ctx();
    for (levels, expected) in [
        (
            Value::Tuple(vec![]),
            "not enough arguments for format string (got 0)",
        ),
        (
            Value::Tuple(vec![Value::int(2)]),
            "can't multiply sequence by non-int of type 'list'",
        ),
        (
            Value::Tuple(vec![Value::int(2), Value::int(3)]),
            "not all arguments converted during string formatting (required 1, got 2)",
        ),
    ] {
        let result = crate::class_identity::Identity::construct(
            &FIXED_CLASS.identity(),
            &c,
            &[Value::int(2), levels],
            &[],
        );
        match result {
            Err(crate::NativeError::Core(bela_core::Error::Type(message))) => {
                assert_eq!(message, expected)
            }
            _ => panic!("expected the source TypeError"),
        }
    }
    let negative = bela_core::Integer::from(i64::MIN).mul(&bela_core::Integer::from(2));
    let b = crate::class_identity::Identity::construct(
        &FIXED_CLASS.identity(),
        &c,
        &[Value::Int(negative.clone()), Value::int(2)],
        &[],
    )
    .unwrap();
    assert_eq!(
        attr::get(&c, &b, "particle_locations")
            .unwrap()
            .py_repr()
            .unwrap(),
        "[(), ()]"
    );
    let b = crate::class_identity::Identity::construct(
        &FIXED_CLASS.identity(),
        &c,
        &[Value::int(2), Value::Int(negative)],
        &[],
    )
    .unwrap();
    assert_eq!(
        attr::get(&c, &b, "particle_locations")
            .unwrap()
            .py_repr()
            .unwrap(),
        "[]"
    );
}
