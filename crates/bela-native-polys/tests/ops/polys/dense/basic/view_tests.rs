use super::{Ctx, Value, descend_single, ground_edge, ground_p_none, nest_with, to_dict};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

#[test]
fn singleton_descent_stops_and_propagates_errors() {
    let mut calls = 0;
    assert_eq!(
        descend_single(0, 4, |value| {
            calls += 1;
            Ok::<_, ()>((value < 2).then_some(value + 1))
        }),
        Ok(None)
    );
    assert_eq!(calls, 3);
    assert_eq!(descend_single(0, 0, |_| Err(())), Ok(Some(0)));
    assert_eq!(descend_single(0, 1, |_| Err("index")), Err("index"));
}

#[test]
fn groundness_does_not_read_a_leaf_after_a_non_singleton() {
    assert_eq!(
        ground_p_none(0, 1, |_| Ok::<_, ()>(None), |_| panic!("unreachable")),
        Ok(false)
    );
    assert_eq!(ground_p_none(0, 0, |_| Err("unused"), |_| Ok(1)), Ok(true));
    assert_eq!(ground_p_none(0, 0, |_| Err("unused"), |_| Ok(2)), Ok(false));
    assert_eq!(
        ground_p_none(0, 0, |_| Err("unused"), |_| Err("length")),
        Err("length")
    );
}

#[test]
fn edge_includes_the_ground_level_and_preserves_errors() {
    assert_eq!(ground_edge(0, 0, |v| Ok::<_, ()>(v + 1)), Ok(1));
    assert_eq!(ground_edge(0, 3, |v| Ok::<_, ()>(v + 1)), Ok(4));
    assert_eq!(ground_edge(0, 3, |_| Err::<i32, _>("index")), Err("index"));
}

#[test]
fn nesting_handles_zero_and_negative_levels_without_wrapping() {
    assert_eq!(nest_with(7, 0, |_| panic!("unreachable")), 7);
    assert_eq!(nest_with(7, -1, |_| panic!("unreachable")), 7);
    assert_eq!(nest_with(0, 3, |v| v + 1), 3);
}

#[test]
fn negative_dense_levels_walk_empty_lists_and_report_scalar_length_errors() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for value in [
        Value::List(vec![]),
        Value::List(vec![Value::List(vec![]), Value::List(vec![])]),
    ] {
        assert!(
            matches!(to_dict(&c, &value, -1, None, false).unwrap(), Value::Dict(entries) if entries.is_empty())
        );
    }
    let error = to_dict(&c, &Value::List(vec![Value::int(1)]), -1, None, false).unwrap_err();
    assert!(error.to_string().contains("has no len"), "{error}");
}
