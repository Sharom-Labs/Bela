use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_end_assuming() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native._end_assuming").unwrap();
    let err = op
        .run(&ctx, &bind::<&str>(op, vec![Value::int(0)], []).unwrap())
        .unwrap_err();
    assert!(err.to_string().contains("original context"));
}
