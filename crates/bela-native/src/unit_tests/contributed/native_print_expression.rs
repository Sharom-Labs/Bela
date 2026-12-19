use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};
use bela_core::Special;

#[test]
fn test_native_print_expression() {
    let c = context();
    let input = c
        .mul([c.special(Special::Pi), c.sqrt(&c.integer(2)).unwrap()])
        .unwrap();
    let result = call(
        &Ctx::new(c, &NativeHost),
        "native.print",
        vec![Value::Expr(input)],
    )
    .unwrap();
    assert_eq!(result.as_str(), Some("π·√2"));
}
