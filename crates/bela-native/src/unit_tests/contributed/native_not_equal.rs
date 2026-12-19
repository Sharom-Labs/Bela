use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_not_equal() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.NotEqual").unwrap();
    let x = c.symbol("x");
    let out = op
        .run(
            &ctx,
            &bind::<&str>(op, vec![Value::Expr(x.clone()), Value::int(0)], []).unwrap(),
        )
        .unwrap();
    let condition = out.as_expr().unwrap();
    assert_eq!(c.subs(condition, &x, &c.one()).unwrap(), c.boolean(true));
    assert_eq!(c.subs(condition, &x, &c.zero()).unwrap(), c.boolean(false));
}
