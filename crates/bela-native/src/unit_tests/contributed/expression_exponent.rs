use super::op_expression_head::{call, context, expr, of};
use crate::Value;

#[test]
fn test_expression_exponent() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let half = c.rational(1, 2).unwrap();
    assert_eq!(of("exponent", &c.pow(&x, &half).unwrap()).unwrap(), half);
    // base and exponent rebuild the power through its head.
    let e = c.pow(&c.add([x.clone(), c.one()]).unwrap(), &y).unwrap();
    let head = call("head", vec![Value::Expr(e.clone())]).unwrap();
    let parts = [of("base", &e).unwrap(), of("exponent", &e).unwrap()];
    let rebuilt = call(
        "apply_head",
        [head].into_iter().chain(parts.map(Value::Expr)).collect(),
    );
    assert_eq!(expr(rebuilt.unwrap()), e);
    assert!(of("exponent", &x).is_err());
}
