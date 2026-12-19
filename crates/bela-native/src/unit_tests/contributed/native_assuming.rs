use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_assuming() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.assuming").unwrap();
    let args = vec![Value::Expr(c.boolean(false))];
    let err = op
        .run(&ctx, &bind::<&str>(op, args, []).unwrap())
        .unwrap_err();
    assert!(err.to_string().contains("contradictory assumption"));
}
