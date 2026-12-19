use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};

#[test]
fn test_substitute_expression() {
    let c = context();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let x_squared = c.pow(&x, &c.integer(2)).unwrap();
    let source = c.pow(&x, &c.integer(6)).unwrap();
    let replacements = Value::Dict(vec![
        (Value::Expr(x), Value::int(2)),
        (Value::Expr(x_squared), Value::Expr(y.clone())),
    ]);
    let actual = call(
        &Ctx::new(c, &NativeHost),
        "native.substitute",
        vec![Value::Expr(source), replacements],
    )
    .unwrap();
    assert_eq!(actual.as_expr(), Some(&c.pow(&y, &c.integer(3)).unwrap()));
}
