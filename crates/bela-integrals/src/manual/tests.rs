use super::ManualContextInternal;
use crate::Context;
use crate::expr::{Expr, Func};
#[allow(unused_imports)]
use crate::prelude::*;

#[test]
fn manual_search_releases_keys_and_parts_after_failure() {
    let c = Context::new();
    let key = c.symbol("manual_search_key");
    let parts = c.symbol("manual_parts_key");
    let failure = || -> crate::Result<()> {
        let _outer = c.search_step(key.clone()).unwrap();
        assert!(c.search_step(key.clone()).is_none());
        {
            let _inner = c.search_step(parts.clone()).unwrap();
            c.parts_u_bump(&parts);
        }
        assert_eq!(c.parts_u_count(&parts), 1);
        Err(crate::Error::InvalidArgument("trial failed".into()))
    };
    assert!(failure().is_err());
    assert_eq!(c.parts_u_count(&parts), 0);
    assert!(c.search_step(key).is_some());
}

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

/// The Chebyshev polynomial of such a degree takes more memory than there is.
#[test]
fn a_large_multiple_of_an_angle_is_not_expanded() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let cos = |n: i64| c.mf(Func::Cos, &c.mul_(vec![c.int(n), x.clone()]));
    let f = c.pow_(&c.add2_(&cos(20_000), &cos(1)), &c.int(-1));
    let (_, used) = bela_par::work::limited(1_000_000, || {
        assert!(crate::has_integral(&c.manualintegrate(&f, &x).unwrap()));
    });
    assert!(used.is_some());
}
