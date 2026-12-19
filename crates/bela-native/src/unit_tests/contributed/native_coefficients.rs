use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};

#[test]
fn test_native_coefficients() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let xy = c.mul([x.clone(), y.clone()]).unwrap();
    let input = c
        .add([
            c.mul([c.integer(3), xy.clone()]).unwrap(),
            c.mul([c.integer(2), y.clone()]).unwrap(),
        ])
        .unwrap();
    let Value::Dict(entries) = call(
        &ctx,
        "Expr.coefficients",
        vec![Value::Expr(input), Value::Expr(x), Value::Expr(y.clone())],
    )
    .unwrap() else {
        panic!("expected a monomial-to-coefficient dictionary");
    };
    assert_eq!(entries.len(), 2);
    for (monomial, coefficient) in [(xy, c.integer(3)), (y, c.integer(2))] {
        assert!(
            entries
                .iter()
                .any(|(key, value)| key.as_expr() == Some(&monomial)
                    && value.as_expr() == Some(&coefficient))
        );
    }
}
