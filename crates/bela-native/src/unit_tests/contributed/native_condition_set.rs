use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_condition_set() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.ConditionSet").unwrap();
    let args = vec![Value::Expr(c.symbol("x")), Value::Bool(false)];
    let err = op
        .run(&ctx, &bind::<&str>(op, args, []).unwrap())
        .unwrap_err();
    assert!(err.to_string().contains("not_equal_to"));
}
