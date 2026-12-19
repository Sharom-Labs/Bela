use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_factor_separation() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let factors = c
        .mul([c.add([x, c.one()]).unwrap(), c.add([y, c.one()]).unwrap()])
        .unwrap();
    let input = c.expand(&factors).unwrap();
    let op = find("native.separate_variables").unwrap();
    let args = bind(
        op,
        vec![Value::Expr(input)],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    assert_eq!(op.run(&ctx, &args).unwrap().as_expr(), Some(&factors));
}
