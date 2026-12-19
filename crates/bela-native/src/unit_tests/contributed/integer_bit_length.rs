use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_integer_bit_length() {
    let op = find("Integer.bit_length").unwrap();
    let c = Context::global();
    let args = bind::<&str>(op, vec![Value::Expr(c.integer(i64::MIN))], []).unwrap();
    assert!(
        matches!(op.run(&Ctx::new(c, &NativeHost), &args), Ok(Value::Int(n)) if n.to_i64() == Some(64))
    );
}
