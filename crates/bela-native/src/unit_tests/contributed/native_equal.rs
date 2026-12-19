use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_equal() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.Equal").unwrap();
    let out = op
        .run(
            &ctx,
            &bind::<&str>(op, vec![Value::int(5), Value::int(5)], []).unwrap(),
        )
        .unwrap();
    assert_eq!(out.as_expr(), Some(&c.boolean(true)));
}
