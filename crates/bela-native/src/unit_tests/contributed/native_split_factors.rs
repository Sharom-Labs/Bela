use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_split_factors() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let five = c.integer(5);
    let input = c.mul([five.clone(), x.clone()]).unwrap();
    let op = find("Expr.split_factors").unwrap();
    let args = bind(
        op,
        vec![Value::Expr(input)],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    let Value::RuntimeObject(parts) = op.run(&ctx, &args).unwrap() else {
        panic!("expected named split fields")
    };
    assert_eq!(
        parts.attribute("independent").unwrap().as_expr(),
        Some(&five)
    );
    assert_eq!(parts.attribute("dependent").unwrap().as_expr(), Some(&x));
    assert!(
        matches!(parts.attribute("operation").unwrap(), Value::Class(name) if name.as_ref() == "Mul")
    );
}
