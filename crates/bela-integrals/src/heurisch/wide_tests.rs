use super::HeurischOpts;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Func, Integer};

#[test]
fn ordinary_exponential_conversion_errors_are_not_widened() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let argument = c.add_(vec![x.clone(), a, c.int(-7)]);
    let f = c.func(Func::Exp, &[argument]).unwrap();
    assert!(matches!(
        c.heurisch(&f, &x, &HeurischOpts::default()),
        Err(crate::Error::Polynomial(_))
    ));
}

#[test]
fn huge_exponential_coefficient_round_trips_in_heurisch() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let n = c.integer(Integer::from_big(num_bigint::BigInt::from(u64::MAX) + 2u8));
    let f = c
        .func(Func::Ei, &[c.add_(vec![x.clone(), n.clone()])])
        .unwrap();
    let result = c
        .heurisch(&f, &x, &HeurischOpts::default())
        .unwrap()
        .unwrap();
    let exp_n = c.func(Func::Exp, std::slice::from_ref(&n)).unwrap();
    let exp_x = c.func(Func::Exp, std::slice::from_ref(&x)).unwrap();
    let expected = c.add_(vec![
        c.mul_(vec![x, f.clone()]),
        c.mul_(vec![n, f]),
        c.neg_(&c.mul_(vec![exp_n, exp_x])),
    ]);
    assert_eq!(result, expected);
    assert!(crate::build::take_pending_error().is_none());
}

/// The polynomials of these methods can't have such a degree, which leaves the
/// integral as it is.
#[test]
fn a_power_too_large_for_the_polynomials_is_not_integrated() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for source in ["x**(10**9)*tan(x)", "1/(x**(10**9) + sin(x))"] {
        let f = bela_parsing::sympy::parse_expr(&c, source).unwrap();
        let found = crate::integrate(&c, &f, std::slice::from_ref(&x));
        assert!(crate::has_integral(&found.unwrap()), "{source}");
    }
}

/// The work of the method for `source`, which has no antiderivative that it finds.
fn work_without_an_answer(source: &str) -> u64 {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let f = bela_parsing::sympy::parse_expr(&c, source).unwrap();
    let method = || c.heurisch(&f, &x, &HeurischOpts::default()).unwrap();
    let (answer, work) = bela_par::work::limited(u64::MAX / 2, method).unwrap();
    assert!(answer.is_none(), "{source}");
    work
}

/// Terms with other powers than the integrand aren't tried, and a problem that
/// another order of the replacements gives again is solved once. No ansatz is made
/// where the derivatives have functions that aren't variables. Without that the work
/// was 5,900,000, 38,300,000, 7,500,000, and 18,100,000.
#[test]
fn products_of_symbolic_powers_take_little_work() {
    for (source, most) in [
        (
            "(e + f*x)**m*csch(c + d*x)**2*(a + b*coth(c + d*x))**n",
            50_000,
        ),
        (
            "(e + f*x)**m*csc(c + d*x)**2*(a + b*cot(c + d*x))**n",
            600_000,
        ),
        ("(c + d*x)**m*csch(a + b*x)**n*coth(a + b*x)**p", 40_000),
        ("(c + d*x)**m*sin(a + b*x)**n*tan(a + b*x)**p", 130_000),
    ] {
        let work = work_without_an_answer(source);
        assert!(work < most, "{source}: {work}");
    }
}
