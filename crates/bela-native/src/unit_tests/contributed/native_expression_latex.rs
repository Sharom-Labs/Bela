use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};

#[test]
fn test_native_expression_latex() {
    let c = context();
    let input = c.sqrt(&c.add([c.symbol("x"), c.one()]).unwrap()).unwrap();
    let result = call(
        &Ctx::new(c, &NativeHost),
        "native.to_latex",
        vec![Value::Expr(input)],
    )
    .unwrap();
    assert_eq!(result.as_str(), Some(r"\sqrt{x + 1}"));
}
