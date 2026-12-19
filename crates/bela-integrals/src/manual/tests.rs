use crate::Context;
use crate::expr::{Expr, Func};
#[allow(unused_imports)]
use crate::prelude::*;

#[test]
fn manualintegrate_basic_rules() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let f = |g: Func| c.mf(g, &x);
    let mi = |e: &Expr| c.manualintegrate(e, &x).unwrap().to_string();
    assert_eq!(mi(&f(Func::Sin)), "-cos(x)");
    assert_eq!(mi(&f(Func::Log)), "x*log(x) - x");
    assert_eq!(
        mi(&c.mul_(vec![x.clone(), f(Func::Exp)])),
        "x*exp(x) - exp(x)"
    );
    assert_eq!(mi(&f(Func::Tan)), "-log(cos(x))");
    let g = c.mul_(vec![
        c.pow_(&f(Func::Cos), &c.int(4)),
        c.pow_(&f(Func::Sin), &c.int(3)),
    ]);
    assert_eq!(mi(&g), "cos(x)**7/7 - cos(x)**5/5");
}
