use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{
    Context,
    assume::{Fact, ask},
};

#[test]
fn test_declare_symbol() {
    bela_engine::install_all();

    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.Symbol").unwrap();
    let run = |domain| {
        op.run(
            &ctx,
            &bind(op, vec![Value::str("t")], [("domain", Value::Expr(domain))]).unwrap(),
        )
    };
    let interval = c
        .interval(&c.integer(1), &c.integer(2), false, false)
        .unwrap();
    let hold = run(interval.clone()).unwrap();
    let symbol = hold.as_expr().unwrap();
    assert_eq!(ask(symbol, Fact::Positive), Some(true));
    assert!(c.set_in(&interval, symbol).unwrap());
    assert!(
        run(c.empty_set())
            .unwrap_err()
            .to_string()
            .contains("empty intersection")
    );
}
