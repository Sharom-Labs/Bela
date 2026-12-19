use super::op_expression_head::{context, of};
use bela_core::Compound;

#[test]
fn test_expression_integrand() {
    let c = context();
    let (x, n) = (c.symbol("x"), c.symbol("n"));
    let square = c.pow(&x, &c.int(2)).unwrap();
    let limit = c.tuple(&[x.clone(), c.int(0), c.one()]).unwrap();
    let integral = c
        .limits_new(Compound::Integral, &square, &[limit], 1)
        .unwrap();
    assert_eq!(of("integrand", &integral).unwrap(), square);
    let limit = c.tuple(&[x.clone(), c.one(), n]).unwrap();
    let sum = c.limits_new(Compound::Sum, &x, &[limit], 1).unwrap();
    assert!(of("integrand", &sum).is_err());
}
