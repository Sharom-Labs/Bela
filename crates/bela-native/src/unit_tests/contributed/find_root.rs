use crate::payload::{self, Attempt};
use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_find_root() {
    let c = Context::global();
    let x = c.symbol("x");
    let f = c.sub(&c.pow_(&x, &c.integer(2)), &c.integer(2)).unwrap();
    let op = find("native.find_root").unwrap();
    let args = bind(
        op,
        vec![Value::Expr(f), Value::Expr(x)],
        [
            ("over", Value::Tuple(vec![Value::int(1), Value::int(2)])),
            ("method", Value::str("itp")),
        ],
    )
    .unwrap();
    let ctx = Ctx::new(c, &NativeHost);
    let root = op.run(&ctx, &args).unwrap();
    let attr = |name: &str| match payload::get_attr(&ctx, &root, name) {
        Some(Ok(Attempt::Handled(value))) => value,
        _ => panic!("missing attribute {name}"),
    };
    let Value::Dict(evidence) = attr("evidence") else {
        panic!("missing evidence")
    };
    assert!(
        evidence
            .iter()
            .any(|(k, v)| k.as_str() == Some("certified") && matches!(v, Value::Bool(true)))
    );
    let Value::Tuple(bounds) = attr("enclosure") else {
        panic!("missing enclosure")
    };
    let real = |v: &Value| v.as_expr().unwrap().as_number().unwrap().to_f64();
    assert!(real(&bounds[0]).powi(2) < 2.0 && real(&bounds[1]).powi(2) > 2.0);
}
