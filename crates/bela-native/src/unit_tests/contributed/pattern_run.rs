use super::op_expression_head::{call, context, expr, items};
use crate::Value;

#[test]
fn test_pattern_run() {
    let c = context();
    let u = expr(call("PatternVariable", vec![Value::str("u")]).unwrap());
    // Iterating a pattern variable yields its run marker, once.
    let run = items(call("pattern_run", vec![Value::Expr(u.clone())]).unwrap());
    assert_eq!(run.len(), 1);
    let marker = expr(run[0].clone());
    assert_ne!(marker, u);
    // f(*u) matches f with any arguments and binds u to them.
    let f = bela_core::function::FunctionHead::undefined("f", &[]).unwrap();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let pattern = c.apply_(&f, vec![marker.clone()]);
    let subject = c.apply_(&f, vec![x.clone(), y.clone()]);
    let found = call("match", vec![Value::Expr(subject), Value::Expr(pattern)]).unwrap();
    let ctx = crate::Ctx::new(c, &crate::NativeHost);
    let bound = crate::payload::item(&ctx, &found, &Value::Expr(u)).unwrap().unwrap();
    let bound: Vec<_> = items(bound).into_iter().map(expr).collect();
    assert_eq!(bound, [x.clone(), y]);
    // Only a pattern variable unpacks.
    assert!(call("pattern_run", vec![Value::Expr(x)]).is_err());
    assert!(call("pattern_run", vec![Value::Expr(marker)]).is_err());
}
