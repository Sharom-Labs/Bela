use super::*;
use crate::expr::Context;
use crate::expr::Func;

#[test]
fn heurisch_hook_propagates_recursion_instead_of_stopping_as_unported() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let numerator = c.func_(Func::Log, vec![c.pow_(&x, &c.rat(1.into(), 3.into()))]);
    let denominator = c.func_(Func::Log, vec![c.mul_(vec![c.zoo(), x.clone()])]);
    let f = c.div_(&numerator, &denominator);
    for conds in [Conds::Piecewise, Conds::None] {
        let error = c.heurisch_hook(&f, &x, conds).unwrap_err();
        assert!(crate::recursion::is_recursion_error(&error), "{error:?}");
        crate::build::take_deferred_error();
    }
}
