//! `Integral._eval_simplify` (the kernel's, `bela_core::integration`) with
//! `doit`, which integrates.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::simplify_settings::SimplifyOpts;
use crate::expr::{Compound, Context};

#[test]
fn integral_simplify_honors_doit_option() {
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let limit = c.tuple(&[x.clone(), c.one(), a.clone()]).unwrap();
    let integral = c
        .limits_new(
            Compound::Integral,
            &c.mul_(vec![c.int(2), x.clone()]),
            std::slice::from_ref(&limit),
            1,
        )
        .unwrap();
    let expected = c.mul_(vec![
        c.int(2),
        c.limits_new(Compound::Integral, &x, &[limit], 1).unwrap(),
    ]);
    assert_eq!(
        c.simplify(
            &integral,
            SimplifyOpts {
                doit: false,
                ..SimplifyOpts::default()
            }
        )
        .unwrap(),
        expected
    );
    assert_eq!(
        c.simplify(&integral, SimplifyOpts::default()).unwrap(),
        c.sub_(&c.pow_(&a, &c.int(2)), &c.one())
    );
}
