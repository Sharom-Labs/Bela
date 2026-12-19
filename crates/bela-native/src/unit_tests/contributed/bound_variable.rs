use super::op_expression_head::{call, context};
use crate::Value;
use crate::payload::{Attempt, CompareOp};

#[test]
fn test_bound_variable() {
    let c = context();
    let ctx = crate::Ctx::new(c, &crate::NativeHost);
    let x = c.symbol("x");
    let make = |over: Value| call("BoundVariable", vec![Value::Expr(x.clone()), over]);
    let pair = |a, b| Value::Tuple(vec![Value::int(a), Value::int(b)]);
    let reversed = make(pair(1, 0)).unwrap();
    // over is kept exactly as given, direction included.
    let Some(Ok(Attempt::Handled(Value::Tuple(over)))) =
        crate::payload::get_attr(&ctx, &reversed, "over")
    else {
        panic!("expected the pair")
    };
    assert_eq!(over[0].as_expr(), Some(&c.one()));
    let equal = |a: &Value, b: &Value| {
        matches!(
            crate::payload::compare(&ctx, a, b, CompareOp::Eq),
            Some(Ok(Attempt::Handled(Value::Bool(true))))
        )
    };
    assert!(equal(&reversed, &make(pair(1, 0)).unwrap()));
    assert!(!equal(&reversed, &make(pair(0, 1)).unwrap()));
    let indefinite = make(Value::None).unwrap();
    assert!(matches!(
        crate::payload::get_attr(&ctx, &indefinite, "over"),
        Some(Ok(Attempt::Handled(Value::None)))
    ));
    assert!(make(Value::Tuple(vec![Value::int(0); 3])).is_err());
}
