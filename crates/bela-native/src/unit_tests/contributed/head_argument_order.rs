use super::op_expression_head::{call, context, sin};
use crate::Value;

#[test]
fn test_head_argument_order() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let order = |e| {
        let head = call("head", vec![Value::Expr(e)]).unwrap();
        match call("argument_order", vec![head]).unwrap() {
            Value::Str(s) => s.to_string(),
            _ => panic!("expected a string"),
        }
    };
    assert_eq!(order(c.add([x.clone(), y.clone()]).unwrap()), "commutative");
    assert_eq!(
        order(c.mul([x.clone(), y.clone()]).unwrap()),
        "partially_commutative"
    );
    assert_eq!(order(c.pow(&x, &y).unwrap()), "positional");
    assert_eq!(order(sin(&x)), "positional");
    // Only heads have an argument order.
    assert!(call("argument_order", vec![Value::int(1)]).is_err());
}
