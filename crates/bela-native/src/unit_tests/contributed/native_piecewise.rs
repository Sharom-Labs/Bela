use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_piecewise() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.Piecewise").unwrap();
    let false_branch = Value::Tuple(vec![Value::int(5), Value::Expr(c.boolean(false))]);
    let out = op
        .run(
            &ctx,
            &bind(op, vec![false_branch], [("otherwise", Value::int(6))]).unwrap(),
        )
        .unwrap();
    assert_eq!(out.as_expr(), Some(&c.integer(6)));
}
