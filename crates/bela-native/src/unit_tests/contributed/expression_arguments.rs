use super::op_expression_head::{call, context, expr, items};
use crate::Value;

#[test]
fn test_expression_arguments() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let arguments = |e| items(call("arguments", vec![Value::Expr(e)]).unwrap());
    // A positional head keeps its order; leaves have no arguments.
    let power = c.pow(&x, &c.int(3)).unwrap();
    let got: Vec<_> = arguments(power).into_iter().map(expr).collect();
    assert_eq!(got, [x.clone(), c.int(3)]);
    assert!(arguments(x.clone()).is_empty());
    assert!(arguments(c.int(3)).is_empty());
    // The engine form shows through: x - y is a sum with the term -y.
    let mut got: Vec<_> = arguments(c.sub(&x, &y).unwrap())
        .into_iter()
        .map(expr)
        .collect();
    got.sort_by_key(ToString::to_string);
    let mut want = vec![x, c.neg(&y).unwrap()];
    want.sort_by_key(ToString::to_string);
    assert_eq!(got, want);
}
