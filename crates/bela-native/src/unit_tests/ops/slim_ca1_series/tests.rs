//! Native (hostless) S1 policy tests, mirrored to the implementation module.
use super::*;
use crate::ops::slim_ca1_support::require;
use crate::{Ctx, NativeHost, Op, Result, Value, bind};
use std::sync::Arc;

fn call(c: &Ctx<'_>, op: &'static Op, xs: Vec<Value>, kw: Vec<(&str, Value)>) -> Result<Value> {
    let a = bind(op, xs, kw)?;
    (op.kernel)(c, &a)
}
fn slice(start: i64, stop: i64, step: i64) -> Value {
    Value::Slice(Arc::new(crate::slice::Slice {
        start: Value::int(start),
        stop: Value::int(stop),
        step: Value::int(step),
        original: None,
    }))
}

#[test]
fn native_nested_sequences_defaults_and_indexing() {
    bela_engine::install_all();
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let n = core.symbol("n");
    let limits = Value::Tuple(vec![Value::Expr(n.clone()), Value::int(0), Value::int(4)]);
    let seq = call(
        &c,
        &SEQ_FORMULA,
        vec![Value::Expr(n.clone()), limits],
        vec![],
    )
    .unwrap();
    let result = call(&c, &SEQ_ITEM, vec![seq.clone(), slice(1, 4, 2)], vec![]).unwrap();
    let Value::List(xs) = result else {
        panic!("list result")
    };
    assert_eq!(xs.len(), 2);
    assert_eq!(require(&c, &xs[0]).unwrap(), core.integer(1));
    assert_eq!(require(&c, &xs[1]).unwrap(), core.integer(3));
    let combined = call(
        &c,
        &SEQ_ADD,
        vec![Value::List(vec![
            seq.clone(),
            Value::Tuple(vec![seq.clone()]),
        ])],
        vec![("evaluate", Value::Bool(false))],
    )
    .unwrap();
    let g = call(&c, &SEQ_GEN, vec![combined], vec![]).unwrap();
    assert!(c.host.builtin_type_is(&g, "tuple", false).unwrap());
    let a = bind(
        &SEQ_MUL,
        vec![seq.clone()],
        vec![("evaluate", Value::Bool(false))],
    )
    .unwrap();
    assert!(matches!(a.value(1), Value::Bool(false)));
    let bad = call(&c, &SEQ_ADD, vec![Value::None], vec![]).unwrap_err();
    assert!(bad.to_string().contains("Input must be Sequences"));
    let bad = call(&c, &SEQ_RAW, vec![Value::str("Missing")], vec![]).unwrap_err();
    assert!(bad.to_string().contains("Missing is not a sequence class"));
}

#[test]
fn native_order_pair_validation_and_ignored_keywords() {
    bela_engine::install_all();
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let x = Value::Expr(core.symbol("x"));
    let cls = Value::Class("Order".into());
    let result = call(
        &c,
        &ORDER_NEW,
        vec![
            cls.clone(),
            x.clone(),
            Value::Tuple(vec![x.clone(), Value::int(0)]),
        ],
        vec![("ignored", Value::Bool(false))],
    )
    .unwrap();
    assert_eq!(
        require(&c, &result).unwrap(),
        core.order(&core.symbol("x"), Some(&[(core.symbol("x"), core.zero())]))
            .unwrap()
    );
    let error = call(
        &c,
        &ORDER_NEW,
        vec![cls, x.clone(), Value::List(vec![x])],
        vec![],
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("too many values to unpack (expected 2, got 1)")
    );
}
