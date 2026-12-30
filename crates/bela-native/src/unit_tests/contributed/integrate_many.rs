use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_integrate_many() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let y = c.symbol("y");
    let op = find("integrate_many").unwrap();
    let expression = |e| Value::Expr(e);
    let inputs = Value::List(vec![
        Value::Tuple(vec![expression(x.clone()), expression(x.clone())]),
        Value::Tuple(vec![
            expression(y.clone()),
            Value::Tuple(vec![expression(y), Value::int(0), Value::int(1)]),
        ]),
    ]);
    let out = op
        .run(&ctx, &bind::<&str>(op, vec![inputs], []).unwrap())
        .unwrap();
    let Value::List(results) = out else {
        panic!("expected an ordered list")
    };
    assert_eq!(results.len(), 2);
    assert!(matches!(&results[0], Value::Expr(e) if *e == c.half() * x.powi(2)));
    assert!(matches!(&results[1], Value::Expr(e) if *e == c.half()));
}
