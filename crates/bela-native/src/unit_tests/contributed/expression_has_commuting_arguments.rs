use super::op_expression_head::{call, context};
use crate::Value;

#[test]
fn test_expression_has_commuting_arguments() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let commuting = |e| match call("has_commuting_arguments", vec![Value::Expr(e)]).unwrap() {
        Value::Bool(b) => b,
        _ => panic!("expected a bool"),
    };
    assert!(commuting(c.add([x.clone(), y.clone()]).unwrap()));
    assert!(commuting(c.mul([x.clone(), y.clone()]).unwrap()));
    assert!(!commuting(c.pow(&x, &y).unwrap()));
    assert!(!commuting(x));
}
