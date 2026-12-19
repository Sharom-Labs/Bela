use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_evaluate_held_math() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let parse = find("parse").unwrap();
    let held = parse
        .run(
            &ctx,
            &bind(
                parse,
                vec![Value::str("sin(0) + 2**3")],
                [("hold", Value::Bool(true))],
            )
            .unwrap(),
        )
        .unwrap();
    let eval = find("HeldExpression.evaluate").unwrap();
    let value = eval
        .run(&ctx, &bind::<&str>(eval, vec![held.clone()], []).unwrap())
        .unwrap();
    assert_eq!(value.as_expr(), Some(&c.integer(8)));
    assert_eq!(held.py_str().unwrap(), "sin(0) + 2**3");
}
