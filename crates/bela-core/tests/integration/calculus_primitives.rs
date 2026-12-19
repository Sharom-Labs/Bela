//! Kernel-only calculus: these tests never install an upper subsystem.
use bela_core::{Context, Error};

#[test]
fn accumulation_bounds_arithmetic_needs_no_domain_provider() {
    let c = Context::new();
    let a = c.accum_new(&c.one(), &c.int(3)).unwrap();
    assert_eq!(
        c.add([a.clone(), c.int(2)]).unwrap(),
        c.accum_new(&c.int(3), &c.int(5)).unwrap()
    );
    assert_eq!(
        c.mul(vec![a.clone(), c.int(2)]).unwrap(),
        c.accum_new(&c.int(2), &c.int(6)).unwrap()
    );
    assert_eq!(
        c.pow(&a, &c.int(2)).unwrap(),
        c.accum_new(&c.one(), &c.int(9)).unwrap()
    );
}

#[test]
fn raw_interval_bounds_stay_below_evaluated_domains() {
    let c = Context::new();
    let domain = c.reals();
    let iv: bela_core::set_node::Iv = c.iv(&domain).unwrap();
    assert_eq!(iv.start, c.neg_oo());
    assert_eq!(iv.end, c.oo());
    assert!(iv.lo && iv.ro);
    let x = c.symbol("x");
    assert!(matches!(
        c.continuous_domain(&x, &x, &domain),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        c.finite_set(vec![c.one()], true),
        Err(Error::Unsupported(_))
    ));
}
