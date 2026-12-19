use super::*;
#[test]
fn snapshot_lists_compare_by_items_and_not_mathematical_metadata() {
    let c = crate::protocols::native_ctx();
    let a = Value::List(vec![Value::List(vec![Value::Bool(true)])]);
    let b = Value::List(vec![Value::List(vec![Value::int(1)])]);
    assert!(equal(&c, &a, &b).unwrap());
    assert!(
        !equal(
            &c,
            &a,
            &Value::Tuple(vec![Value::List(vec![Value::Bool(true)])])
        )
        .unwrap()
    );
}
#[test]
fn snapshot_and_mutable_lists_share_the_list_equality_contract() {
    let c = crate::protocols::native_ctx();
    let snapshot = Value::List(vec![Value::int(1)]);
    let owned = c.host.fresh_list(vec![Value::Bool(true)]).unwrap();
    assert!(equal(&c, &snapshot, &owned).unwrap());
    assert!(equal(&c, &owned, &snapshot).unwrap());
}
