use super::op_expression_head::{call, context, items};
use crate::Value;
use bela_core::Compound;

/// A named field of one limit.
fn field(limit: &Value, name: &str) -> Value {
    let ctx = crate::Ctx::new(context(), &crate::NativeHost);
    match crate::payload::get_attr(&ctx, limit, name) {
        Some(Ok(crate::payload::Attempt::Handled(v))) => v,
        _ => panic!("a BoundVariable has {name}"),
    }
}

#[test]
fn test_expression_limits() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let body = c.mul([x.clone(), y.clone()]).unwrap();
    let tuples = [
        c.tuple(&[x.clone(), c.int(0), c.one()]).unwrap(),
        c.tuple(&[y.clone(), c.int(0), c.int(2)]).unwrap(),
    ];
    let integral = c.limits_new(Compound::Integral, &body, &tuples, 1).unwrap();
    let limits = items(call("limits", vec![Value::Expr(integral)]).unwrap());
    // One limit per variable, in the order given.
    let variables: Vec<_> = limits
        .iter()
        .map(|l| field(l, "variable").as_expr().cloned())
        .collect();
    assert_eq!(variables, [Some(x.clone()), Some(y.clone())]);
    // over is the pair as given.
    let Value::Tuple(over) = field(&limits[1], "over") else {
        panic!("expected (a, b)")
    };
    assert_eq!(over.len(), 2);
    assert_eq!(over[1].as_expr(), Some(&c.int(2)));
    // An indefinite integral's limit runs over nothing given.
    let indefinite = c
        .limits_new(
            Compound::Integral,
            &x,
            &[c.tuple(std::slice::from_ref(&x)).unwrap()],
            1,
        )
        .unwrap();
    let limits = items(call("limits", vec![Value::Expr(indefinite)]).unwrap());
    assert!(matches!(field(&limits[0], "over"), Value::None));
    assert!(call("limits", vec![Value::Expr(body)]).is_err());
}
