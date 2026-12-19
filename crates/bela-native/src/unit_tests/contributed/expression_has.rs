use super::op_expression_head::{call, context, sample, sin};
use crate::Value;
use bela_core::{Compound, Func};

#[test]
fn test_expression_has() {
    let c = context();
    let x = c.symbol("x");
    let has = |e: &bela_core::Expr, q: Value| match call("has", vec![Value::Expr(e.clone()), q])
        .unwrap()
    {
        Value::Bool(b) => b,
        _ => panic!("expected a bool"),
    };
    let e = sample();
    assert!(has(&e, Value::Expr(c.add([x.clone(), c.one()]).unwrap())));
    assert!(has(
        &e,
        call("head", vec![Value::Expr(sin(&c.int(2)))]).unwrap()
    ));
    let cosine = c.func(Func::Cos, std::slice::from_ref(&x)).unwrap();
    assert!(!has(&e, call("head", vec![Value::Expr(cosine)]).unwrap()));
    assert!(!has(&e, Value::Expr(c.add([x.clone(), c.int(2)]).unwrap())));
    // Structural: the bound variable of an integral is still there.
    let limit = c.tuple(&[x.clone(), c.int(0), c.one()]).unwrap();
    let integral = c.limits_new(Compound::Integral, &x, &[limit], 1).unwrap();
    assert!(has(&integral, Value::Expr(x)));
}
