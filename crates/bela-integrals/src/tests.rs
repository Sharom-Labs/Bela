use crate::Context;
use crate::expr::Compound;
use crate::prelude::*;

#[test]
fn polynomial_and_rational() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let lim = c.tuple(std::slice::from_ref(&x)).unwrap();
    let f = c.pow(&x, &c.integer(2)).unwrap();
    let i = c
        .limits_new(Compound::Integral, &f, std::slice::from_ref(&lim), 1)
        .unwrap();
    assert_eq!(i.to_string(), "Integral(x**2, x)");
    let hints = super::IntegralHints::default();
    assert_eq!(c.integral_doit(&i, &hints).unwrap().to_string(), "x**3/3");
    let g = c.div(&c.one(), &c.add([f, c.one()]).unwrap()).unwrap();
    let j = c.limits_new(Compound::Integral, &g, &[lim], 1).unwrap();
    assert_eq!(c.integral_doit(&j, &hints).unwrap().to_string(), "atan(x)");
}
