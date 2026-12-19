use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_exact_unit_conversion() {
    let op = find("sympy_bela.ext.units.convert_to").unwrap();
    let c = Context::new();
    let ctx = Ctx::new(&c, &NativeHost);
    let run = |dst| {
        op.run(
            &ctx,
            &bind::<&str>(
                op,
                vec![
                    Value::Expr(c.integer(36)),
                    Value::str("km/h"),
                    Value::str(dst),
                    Value::str("SI"),
                ],
                [],
            )
            .unwrap(),
        )
    };
    assert!(matches!(run("m/s"), Ok(Value::Expr(e)) if e == c.integer(10)));
    assert!(run("kg").is_err());
}
