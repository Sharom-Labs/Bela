use crate::payload::{self, Attempt};
use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

fn attr(ctx: &Ctx<'_>, v: &Value, name: &str) -> Value {
    match payload::get_attr(ctx, v, name) {
        Some(Ok(Attempt::Handled(value))) => value,
        _ => panic!("missing attribute {name}"),
    }
}

#[test]
fn test_numeric() {
    // The same certified digits through the shared table (and so from C).
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let root2 = c.pow_(&c.integer(2), &c.rational(1, 2).unwrap());
    let op = find("native.numeric").unwrap();
    let args = bind(op, vec![Value::Expr(root2)], [("digits", Value::int(20))]).unwrap();
    let value = op.run(&ctx, &args).unwrap();
    assert_eq!(value.py_str().unwrap(), "1.4142135623730950488");
    let Value::Tuple(bounds) = attr(&ctx, &value, "enclosure") else {
        panic!("missing enclosure")
    };
    let real = |v: &Value| v.as_expr().unwrap().as_number().unwrap().to_f64();
    assert!(real(&bounds[0]).powi(2) <= 2.0 + 1e-15 && real(&bounds[1]).powi(2) >= 2.0 - 1e-15);
    let positional = bind(
        op,
        vec![Value::Expr(c.integer(1)), Value::int(30)],
        [] as [(&str, Value); 0],
    );
    assert!(positional.is_err());
}
