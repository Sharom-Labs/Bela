use super::*;
#[test]
fn native_stream_keeps_positions_and_empty_tuple() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let stream = combinations(
        &c,
        vec![
            Value::List(vec![Value::int(1), Value::int(1), Value::int(2)]),
            Value::int(2),
        ],
    )
    .unwrap();
    let rows = iter::items(&c, &stream).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].py_str().unwrap(), "(1, 1)");
    assert_eq!(rows[1].py_str().unwrap(), "(1, 2)");
    assert_eq!(rows[2].py_str().unwrap(), "(1, 2)");
    let stream = combinations(&c, vec![Value::List(vec![]), Value::int(0)]).unwrap();
    assert_eq!(iter::items(&c, &stream).unwrap().len(), 1);
    assert!(matches!(
        combinations(&c, vec![Value::List(vec![]), Value::int(i64::MAX)]),
        Err(crate::NativeError::Memory)
    ));
}
