mod towers;

use crate::Context;
use crate::expr::Func;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::integrate::{RischOptions, risch_integrate};

#[test]
fn integrals() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let opts = RischOptions::default();
    let ex = c.func(Func::Exp, std::slice::from_ref(&x)).unwrap();
    let f = c.mul([x.clone(), ex]).unwrap();
    let r = risch_integrate(&c, &f, &x, None, &opts).unwrap();
    assert_eq!(r.to_string(), "(x - 1)*exp(x)");
    let lg = c.func(Func::Log, std::slice::from_ref(&x)).unwrap();
    let r = risch_integrate(&c, &lg, &x, None, &opts).unwrap();
    assert_eq!(r.to_string(), "x*log(x) - x");
    let ex2 = c
        .func(Func::Exp, &[c.pow(&x, &c.integer(2)).unwrap()])
        .unwrap();
    let r = risch_integrate(&c, &ex2, &x, None, &opts).unwrap();
    assert_eq!(r.to_string(), "Integral(exp(x**2), x)");
    assert!(matches!(
        r.node(),
        crate::Node::Compound(crate::Compound::NonElementaryIntegral, _)
    ));
}

#[test]
fn log_of_power_is_not_rewritten_to_a_different_function() {
    // log(x**x) - x*log(x) is a step function 2*pi*I*k(x), not 0
    // (docs/known-differences-index.md, bug 11).
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let opts = RischOptions::default();
    let f = c.func(Func::Log, &[c.pow(&x, &x).unwrap()]).unwrap();
    let r = risch_integrate(&c, &f, &x, None, &opts).unwrap();
    assert_eq!(r.to_string(), "-x**2*log(x)/2 - x**2/4 + x*log(x**x)");
    // An identity (b = 1/2): rewritten as before.
    let f = c
        .func(
            Func::Log,
            &[c.pow(&x, &c.rat(1i64.into(), 2i64.into())).unwrap()],
        )
        .unwrap();
    let r = risch_integrate(&c, &f, &x, None, &opts).unwrap();
    assert_eq!(r.to_string(), "x*log(sqrt(x)) - x/2");
}
