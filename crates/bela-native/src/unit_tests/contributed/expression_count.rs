use super::op_expression_head::{call, context, sin};
use crate::Value;

#[test]
fn test_expression_count() {
    let c = context();
    let x = c.symbol("x");
    // 61 distinct nodes, 2**60 occurrences of x in the tree.
    let mut e = x.clone();
    for _ in 0..60 {
        e = c.add([e.clone(), sin(&e)]).unwrap();
    }
    let count = |q: Value| match call("count", vec![Value::Expr(e.clone()), q]).unwrap() {
        Value::Int(n) => i64::try_from(n.to_big()).unwrap(),
        _ => panic!("expected a count"),
    };
    assert_eq!(count(Value::Expr(x.clone())), 1 << 60);
    let sine = call("head", vec![Value::Expr(sin(&x))]).unwrap();
    assert_eq!(count(sine), (1 << 60) - 1);
    assert_eq!(count(Value::Expr(c.symbol("y"))), 0);
}
