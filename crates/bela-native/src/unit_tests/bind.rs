//! Mechanical projections of bound calls retain binding structure.
use crate::op::{Ty, pos, varargs, varkw};
use crate::{Op, Value};

static PROBE: Op = Op::function(
    "bound_projection_probe",
    "tests.bound_projection_probe",
    &[
        pos("first", Ty::Any),
        varargs("rest", Ty::Any),
        varkw("extras"),
    ],
    Ty::Any,
    |_, _| Ok(Value::None),
);

#[test]
fn projecting_a_bound_call_keeps_slots_varargs_and_keyword_order() {
    let original = crate::bind(
        &PROBE,
        vec![Value::int(1), Value::int(2)],
        vec![("z", Value::int(3)), ("a", Value::int(4))],
    )
    .unwrap();
    let mut calls = 0;
    let projected = original
        .try_map_values(|value| {
            calls += 1;
            Ok(Value::Tuple(vec![value.clone()]))
        })
        .unwrap();
    assert_eq!(calls, 4);
    assert!(std::ptr::eq(projected.op, original.op));
    assert!(matches!(projected.value(0), Value::Tuple(v) if v.len() == 1));
    assert!(matches!(original.value(0), Value::Int(_)));
    assert!(projected.given(1).is_none());
    assert!(projected.given(2).is_none());
    assert!(matches!(&projected.varargs[..], [Value::Tuple(_)]));
    assert_eq!(
        projected
            .varkw
            .iter()
            .map(|(key, _)| key.as_str())
            .collect::<Vec<_>>(),
        ["z", "a"]
    );
}
