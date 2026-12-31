use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_plain_simplify() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let square = x.powi(2) + c.int(2) * &x + c.one();
    let run = |name: &str| {
        let op = find(name).unwrap();
        let args = bind::<&str>(op, vec![Value::Expr(square.clone())], []).unwrap();
        op.run(&ctx, &args).unwrap()
    };
    assert!(matches!(run("_plain_simplify"), Value::Expr(e) if e == square));
    assert!(matches!(run("simplify"), Value::Expr(e) if e == (&x + c.one()).powi(2)));
}
