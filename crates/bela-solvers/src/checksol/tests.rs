use super::*;
use crate::expr::Context;

#[test]
fn forced_positive_parameter_cannot_disprove_a_domain_conditional_root() {
    crate::test_support::install_subsystems();
    use crate::assume::Fact;
    let c = Context::new();
    let x = c.symbol("x");
    let k = c.symbol_with("k", &[(Fact::Integer, true)]).unwrap();
    let exponent = c.pow_(&c.neg_(&k), &c.rational(1, 2).unwrap());
    let f = c.pow_(&x, &exponent);
    let candidate = c.pow_(&c.zero(), &c.div_(&c.one(), &exponent));
    assert_eq!(
        c.checksol(&f, &[(x.clone(), c.zero())], CheckOpts::default())
            .unwrap(),
        None
    );
    let solution = [(x.clone(), candidate)];
    assert_eq!(
        c.checksol(&f, &solution, CheckOpts::default()).unwrap(),
        None
    );
    assert_eq!(
        c.checksol(&f, &[(x.clone(), c.one())], CheckOpts::default())
            .unwrap(),
        Some(false)
    );
    let specialized = c.subs_dict(&f, &[(k, c.int(-1))]).unwrap();
    assert_eq!(
        c.checksol(&specialized, &[(x.clone(), c.zero())], CheckOpts::default())
            .unwrap(),
        Some(true)
    );
    assert_eq!(
        c.checksol(&f, &[(x, c.nan())], CheckOpts::default())
            .unwrap(),
        Some(false)
    );
}

#[test]
fn logarithmic_zero_power_candidate_is_still_rejected() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let b = c.symbol("b");
    let log2 = c.func(Func::Log, &[c.int(2)]).unwrap();
    let logb = c.func(Func::Log, std::slice::from_ref(&b)).unwrap();
    let f = c.mul_(vec![c.pow_(&b, &x), c.sub_(&log2, &logb)]);
    let candidate = c.pow_(&c.zero(), &c.div_(&c.one(), &x));
    assert_eq!(
        c.checksol(&f, &[(b, candidate)], CheckOpts::default())
            .unwrap(),
        Some(false)
    );
}

#[test]
fn numeric_nan_is_not_a_zero_residual() {
    let c = Context::new();
    assert_eq!(c.numerically_zero(&c.nan()).unwrap(), Some(false));
    assert_eq!(c.numerically_zero(&c.zero()).unwrap(), Some(true));
}

#[test]
fn only_floats_are_zero_below_a_tolerance() {
    let c = Context::new();
    let root = c.pow_(&c.int(2), &c.rational(1, 2).unwrap());
    for (denominator, expected) in [
        (1, false),
        (1_000_000, false),
        (1_000_000_000, false),
        (3_000_000_000, true),
        (1_000_000_000_000, true),
    ] {
        let re = c.div_(&root, &c.int(denominator));
        let im = c.mul_(vec![c.imaginary_unit(), re.clone()]);
        for exact in [&re, &im] {
            assert_eq!(c.numerically_zero(exact).unwrap(), Some(false));
            let float = c.mul_(vec![c.float(1.5), exact.clone()]);
            assert_eq!(c.numerically_zero(&float).unwrap(), Some(expected));
        }
    }
    assert_eq!(c.numerically_zero(&c.zero()).unwrap(), Some(true));
}
