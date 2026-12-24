//! #28590: the engine, independently of Python, rejects interior poles.
use bela_core::{Context, Func, Special};
use bela_sets::calculus::singularities::Monotonic;
use bela_sets::prelude::CalculusSingularitiesContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

#[test]
fn interior_poles_precede_derivative_tests() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let tan = c.func(Func::Tan, std::slice::from_ref(&x)).unwrap();
    let reciprocal = c.div(&c.one(), &x).unwrap();
    let trig_domain = c.interval(&c.zero(), &c.integer(5), false, false).unwrap();
    let rational_domain = c.interval(&c.integer(-1), &c.one(), false, false).unwrap();
    for (e, domain) in [(&tan, &trig_domain), (&reciprocal, &rational_domain)] {
        assert_eq!(c.is_monotonic(e, domain, &x).unwrap(), Some(false));
        for predicate in [
            Monotonic::Increasing,
            Monotonic::StrictlyIncreasing,
            Monotonic::Decreasing,
            Monotonic::StrictlyDecreasing,
        ] {
            assert_eq!(
                c.monotonicity(e, predicate, domain, &x).unwrap(),
                Some(false)
            );
        }
    }
}

#[test]
fn excluded_pole_endpoints_leave_derivative_tests_in_charge() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let tan = c.func(Func::Tan, std::slice::from_ref(&x)).unwrap();
    let half_pi = c.div(&c.special(Special::Pi), &c.integer(2)).unwrap();
    let trig_domain = c
        .interval(&c.neg(&half_pi).unwrap(), &half_pi, true, true)
        .unwrap();
    assert_eq!(c.is_monotonic(&tan, &trig_domain, &x).unwrap(), Some(true));
    assert_eq!(
        c.monotonicity(&tan, Monotonic::Increasing, &trig_domain, &x)
            .unwrap(),
        Some(true)
    );
    let reciprocal = c.div(&c.one(), &x).unwrap();
    let rational_domain = c.interval(&c.zero(), &c.one(), true, true).unwrap();
    assert_eq!(
        c.is_monotonic(&reciprocal, &rational_domain, &x).unwrap(),
        Some(true)
    );
    assert_eq!(
        c.monotonicity(&reciprocal, Monotonic::Decreasing, &rational_domain, &x)
            .unwrap(),
        Some(true)
    );
}
