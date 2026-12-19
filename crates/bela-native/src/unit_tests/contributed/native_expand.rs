use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_expand() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let y = c.symbol("y");
    let e = c
        .pow(&c.add([x.clone(), y.clone()]).unwrap(), &c.integer(2))
        .unwrap();
    let expected = c
        .add([
            c.pow(&x, &c.integer(2)).unwrap(),
            c.mul([c.integer(2), x, y.clone()]).unwrap(),
            c.pow(&y, &c.integer(2)).unwrap(),
        ])
        .unwrap();
    let op = find("native.expand").unwrap();
    let run = |args| {
        op.run(
            &ctx,
            &bind(op, args, std::iter::empty::<(&str, Value)>()).unwrap(),
        )
        .unwrap()
    };
    assert_eq!(run(vec![Value::Expr(e.clone())]).as_expr(), Some(&expected));
    assert_eq!(
        run(vec![Value::Expr(e.clone()), Value::str("trig")]).as_expr(),
        Some(&e)
    );
}

#[test]
fn test_native_expand_report() {
    use crate::{payload, report_transport};
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let expression = c
        .pow(&c.add([c.symbol("x"), c.one()]).unwrap(), &c.int(2))
        .unwrap();
    let call = |name| {
        let op = find(name).unwrap();
        op.run(
            &ctx,
            &bind(
                op,
                vec![Value::Expr(expression.clone())],
                std::iter::empty::<(&str, Value)>(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    let report = call("native.expand.report");
    assert_eq!(
        report_transport::field(&ctx, &report, "result")
            .unwrap()
            .as_expr(),
        call("native.expand").as_expr()
    );
    let steps = report_transport::field(&ctx, &report, "steps").unwrap();
    let step = payload::item(&ctx, &steps, &Value::int(0))
        .unwrap()
        .unwrap();
    assert_eq!(
        report_transport::field(&ctx, &step, "before")
            .unwrap()
            .as_expr(),
        Some(&expression)
    );
}
