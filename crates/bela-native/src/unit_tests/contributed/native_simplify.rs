use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, Func, assume::Fact};

#[test]
fn test_native_simplify() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol_with("theta", &[(Fact::Real, true)]).unwrap();
    let square = |f| {
        c.pow(&c.func(f, std::slice::from_ref(&x)).unwrap(), &c.integer(2))
            .unwrap()
    };
    let expression = c.add([square(Func::Sin), square(Func::Cos)]).unwrap();
    let op = find("native.simplify").unwrap();
    let run = |kind| {
        op.run(
            &ctx,
            &bind(
                op,
                vec![Value::Expr(expression.clone()), Value::str(kind)],
                std::iter::empty::<(&str, Value)>(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(run("trig").as_expr(), Some(&c.one()));
    assert_eq!(run("logs").as_expr(), Some(&expression));
    let limited = |time| {
        op.run(
            &ctx,
            &bind(op, vec![Value::Expr(expression.clone())], [time]).unwrap(),
        )
        .unwrap()
    };
    // budget=: no work leaves the expression; one unit is enough here.
    assert_eq!(
        limited(("budget", Value::int_u64(0))).as_expr(),
        Some(&expression)
    );
    assert_eq!(limited(("budget", Value::int_u64(1))).as_expr(), Some(&c.one()));
}

#[test]
fn test_native_simplify_report() {
    use crate::report_transport;
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let square = |f| {
        c.pow(&c.func(f, std::slice::from_ref(&x)).unwrap(), &c.int(2))
            .unwrap()
    };
    let expression = c.add([square(Func::Sin), square(Func::Cos)]).unwrap();
    let op = find("native.simplify.report").unwrap();
    let report = op
        .run(
            &ctx,
            &bind(
                op,
                vec![Value::Expr(expression)],
                [("minimum_evidence", Value::str("proved"))],
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        report_transport::field(&ctx, &report, "result")
            .unwrap()
            .as_expr(),
        Some(&c.one())
    );
    let evidence = report_transport::field(&ctx, &report, "evidence").unwrap();
    let level = report_transport::field(&ctx, &evidence, "level").unwrap();
    assert_eq!(ctx.string_value(&level).as_deref(), Some("proved"));
}
