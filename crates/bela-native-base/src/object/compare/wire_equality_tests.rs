use super::*;

fn equivalent(c: &Ctx<'_>, a: &Value, b: &Value, expected: bool) {
    assert!(matches!(rich_equal(c, a, b).unwrap(), Value::Bool(value) if value == expected));
    assert!(matches!(rich_equal(c, b, a).unwrap(), Value::Bool(value) if value == expected));
}

#[test]
fn wire_and_owned_lists_compare_content_at_each_depth() {
    let c = crate::protocols::native_ctx();
    let wire = Value::List(vec![Value::List(vec![Value::int(1)])]);
    let nested = Value::Shared(super::super::list::new(vec![Value::int(1)]).object());
    let owner = Value::Shared(super::super::list::new(vec![nested]).object());
    equivalent(&c, &wire, &owner, true);
    equivalent(&c, &wire, &Value::List(vec![Value::int(1)]), false);
}

#[test]
fn wire_and_owned_dicts_compare_live_content() {
    let c = crate::protocols::native_ctx();
    let wire = Value::Dict(vec![(Value::str("a"), Value::int(1))]);
    let state = super::super::dict::new(super::super::dict::Flavor::Dict);
    let owner = Value::Shared(state.object());
    equivalent(&c, &wire, &owner, false);
    super::super::dict::set_item(&c, &state, Value::str("a"), Value::int(1)).unwrap();
    equivalent(&c, &wire, &owner, true);
    super::super::dict::set_item(&c, &state, Value::str("a"), Value::int(2)).unwrap();
    equivalent(&c, &wire, &owner, false);
}

#[test]
fn wire_dict_order_and_cross_container_types() {
    let c = crate::protocols::native_ctx();
    let first = Value::Dict(vec![
        (Value::str("a"), Value::int(1)),
        (Value::str("b"), Value::int(2)),
    ]);
    let reverse = Value::Dict(vec![
        (Value::str("b"), Value::int(2)),
        (Value::str("a"), Value::int(1)),
    ]);
    equivalent(&c, &first, &reverse, true);
    equivalent(&c, &Value::List(vec![]), &Value::Dict(vec![]), false);
    equivalent(&c, &Value::List(vec![]), &Value::Tuple(vec![]), false);
}
