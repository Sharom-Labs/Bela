use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_split_terms() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let input = c.add([x.clone(), y.clone()]).unwrap();
    let op = find("Expr.split_terms").unwrap();
    let args = bind(
        op,
        vec![Value::Expr(input), Value::Expr(x.clone())],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    let Value::RuntimeObject(parts) = op.run(&ctx, &args).unwrap() else {
        panic!("expected named split fields")
    };
    assert_eq!(parts.attribute("independent").unwrap().as_expr(), Some(&y));
    assert_eq!(parts.attribute("dependent").unwrap().as_expr(), Some(&x));
    assert!(
        matches!(parts.attribute("operation").unwrap(), Value::Class(name) if name.as_ref() == "Add")
    );
}
