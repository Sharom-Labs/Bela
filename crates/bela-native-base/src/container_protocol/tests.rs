use super::*;
use crate::{Host, NativeHost, owned_data, shared_map};
fn next(it: &Value) -> Option<Value> {
    NativeHost.next_item(it).unwrap()
}
#[test]
fn owned_graph_keeps_repeated_rows() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let row = own(c.host, Value::List(vec![Value::int(1)])).unwrap();
    let outer = own(c.host, Value::List(vec![row.clone(), row])).unwrap();
    let mut left = c.host.item_object(&c, &outer, &Value::int(0)).unwrap();
    let right = c.host.item_object(&c, &outer, &Value::int(1)).unwrap();
    c.host
        .set_item_object(&c, &mut left, &Value::int(0), Value::int(9))
        .unwrap();
    assert!(
        matches!(c.host.item_object(&c,&right,&Value::int(0)).unwrap(),Value::Int(n) if n.to_i64()==Some(9))
    );
}
#[test]
fn retained_list_mutation_and_sticky_exhaustion() {
    let state = owned_data::new(Value::List(vec![Value::int(1)])).unwrap();
    let it = NativeHost.iterator(&Value::Shared(state.object())).unwrap();
    assert!(matches!(next(&it), Some(Value::Int(_))));
    owned_data::write(&state, Value::List(vec![Value::int(1), Value::int(2)])).unwrap();
    assert!(next(&it).is_some());
    assert!(next(&it).is_none());
    owned_data::write(
        &state,
        Value::List(vec![Value::int(1), Value::int(2), Value::int(3)]),
    )
    .unwrap();
    assert!(next(&it).is_none());
}
#[test]
fn live_values_and_structural_errors() {
    let state = shared_map::new();
    shared_map::set(&NativeHost, &state, Value::int(1), Value::int(2)).unwrap();
    let it = mapping_iter(&Value::Shared(state.object()), Projection::Values).unwrap();
    shared_map::set(&NativeHost, &state, Value::int(1), Value::int(9)).unwrap();
    assert_eq!(next(&it).unwrap().py_repr().unwrap(), "9");
    assert!(next(&it).is_none());
    let it = mapping_iter(&Value::Shared(state.object()), Projection::Items).unwrap();
    shared_map::set(&NativeHost, &state, Value::int(2), Value::int(3)).unwrap();
    assert!(NativeHost.next_item(&it).is_err());
}
