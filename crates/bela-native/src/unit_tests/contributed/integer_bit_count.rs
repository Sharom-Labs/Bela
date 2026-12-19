use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_integer_bit_count() {
    let op = find("Integer.bit_count").unwrap();
    let c = Context::global();
    let n = c.integer(-(num_bigint::BigInt::from(1u8) << 129usize) - 9);
    let args = bind::<&str>(op, vec![Value::Expr(n)], []).unwrap();
    assert!(
        matches!(op.run(&Ctx::new(c, &NativeHost), &args), Ok(Value::Int(n)) if n.to_i64() == Some(3))
    );
}
