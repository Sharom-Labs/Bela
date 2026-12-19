use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_parse_held_math() {
    let op = find("parse").unwrap();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let args = bind(
        op,
        vec![Value::str("sin(0) + (3 - 1)")],
        [("hold", Value::Bool(true))],
    )
    .unwrap();
    let held = op.run(&ctx, &args).unwrap();
    assert_eq!(held.py_str().unwrap(), "sin(0) + (3 - 1)");
    let args = bind::<&str>(op, vec![Value::str("x.real")], []).unwrap();
    assert!(op.run(&ctx, &args).is_err());
}
