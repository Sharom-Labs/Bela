use super::op_expression_head::{call, context, expr, path, sin};
use crate::Value;

#[test]
fn test_expression_at() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let inner = c.add([x, c.one()]).unwrap();
    let e = c.pow(&sin(&inner), &y).unwrap();
    let at = |p: Value| call("at", vec![Value::Expr(e.clone()), p]);
    assert_eq!(expr(at(path(&[])).unwrap()), e);
    assert_eq!(expr(at(path(&[1])).unwrap()), y);
    assert_eq!(expr(at(path(&[0, 0])).unwrap()), inner);
    assert!(at(path(&[7])).is_err());
    assert!(at(path(&[1, 0])).is_err());
    assert!(at(Value::Tuple(vec![Value::Bool(true)])).is_err());
}
