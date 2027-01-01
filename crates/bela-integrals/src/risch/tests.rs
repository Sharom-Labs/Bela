mod towers;

use crate::Context;
use crate::expr::Func;
use crate::prde::constraints::constant_system;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::extension::{DiffExt, HandleFirst};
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

/// One derivative can take long, so a system stops between them, and not only
/// in the steps before and after. Which step it is depends on the limit.
#[test]
fn a_system_for_constants_ends_once_the_work_is_used_up() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let f = c.func(Func::Exp, std::slice::from_ref(&x)).unwrap();
    let mut de = DiffExt::build(&c, &f, &x, HandleFirst::Log, true, None)
        .ok()
        .unwrap();
    let t = [de.t_list[1].clone()];
    let row = [c.one(), x.clone()];
    let a = c.pm_from_exprs(1, 2, &row, &t).unwrap();
    let u = c.pm_zeros(1, 1, &t);
    assert!(constant_system(&c, &a, &u, &mut de).is_ok());
    let stops = |limit: u64, de: &mut DiffExt| {
        let mut found = None;
        let _ = bela_par::work::limited(limit, || found = constant_system(&c, &a, &u, de).err());
        found.is_some_and(|e| format!("{e:?}").contains("constant_system"))
    };
    assert!((0..200).any(|limit| stops(limit, &mut de)));
}
