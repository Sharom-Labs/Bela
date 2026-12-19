use crate::{Ctx, NativeHost, Value, bind, find, report_transport};
use bela_core::Context;

#[test]
fn test_native_factor_report() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let e = c.add([c.pow(&x, &c.int(2)).unwrap(), c.int(-1)]).unwrap();
    let expected = c
        .mul([
            c.add([x.clone(), c.int(-1)]).unwrap(),
            c.add([x, c.one()]).unwrap(),
        ])
        .unwrap();
    let op = find("native.factor.report").unwrap();
    let report = op
        .run(
            &ctx,
            &bind(
                op,
                vec![Value::Expr(e)],
                [("minimum_evidence", Value::str("proved"))],
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        report_transport::field(&ctx, &report, "result")
            .unwrap()
            .as_expr(),
        Some(&expected)
    );
    let evidence = report_transport::field(&ctx, &report, "evidence").unwrap();
    assert!(crate::unknown::is_unknown(
        &report_transport::field(&ctx, &evidence, "is_complete").unwrap()
    ));
}
