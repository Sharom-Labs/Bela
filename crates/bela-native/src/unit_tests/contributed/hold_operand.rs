use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_hold_operand() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let hold = find("hold").unwrap();
    let input = hold
        .run(&ctx, &bind::<&str>(hold, vec![Value::Expr(x)], []).unwrap())
        .unwrap();
    let Some(Ok(crate::payload::Attempt::Handled(sum))) = crate::payload::binary(
        &ctx,
        &input,
        &input,
        crate::payload::BinaryOp::Add,
        crate::payload::OperandSide::Left,
    ) else {
        panic!("holding repeated operands should not decline addition")
    };
    assert_eq!(sum.py_str().unwrap(), "x + x");
}
