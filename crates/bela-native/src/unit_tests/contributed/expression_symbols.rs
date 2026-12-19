use crate::{Ctx, NativeHost, Value, bind::run_op, find};
use bela_core::Context;

#[test]
fn test_expression_free_symbols() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let body = c.add([x.clone(), y.clone()]).unwrap();
    let integral = c
        .integral_(&body, vec![c.tuple_(vec![x, c.zero(), c.one()])])
        .unwrap();
    let result = run_op(
        &ctx,
        find("native.free_symbols").unwrap(),
        vec![Value::Expr(integral)],
        vec![],
    )
    .unwrap();
    let Value::FrozenSet(symbols) = result else {
        panic!("expected immutable symbol set")
    };
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].as_expr(), Some(&y));
}

#[test]
fn test_expression_bound_symbols() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let interval = c.tuple_(vec![x.clone(), c.zero(), c.one()]);
    let integral = c.integral_(&x, vec![interval.clone(), interval]).unwrap();
    let result = run_op(
        &ctx,
        find("native.bound_symbols").unwrap(),
        vec![Value::Expr(integral)],
        vec![],
    )
    .unwrap();
    let Value::FrozenSet(symbols) = result else {
        panic!("expected immutable symbol set")
    };
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].as_expr(), Some(&x));
}
