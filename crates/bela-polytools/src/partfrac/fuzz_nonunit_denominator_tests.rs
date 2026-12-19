use crate::Context;
#[allow(unused_imports)]
use crate::prelude::*;

#[test]
fn nonfinite_rational_coefficients_keep_normalized_denominators() {
    crate::test_support::install_subsystems();
    crate::install();
    let c = Context::new();
    let x = c.symbol("x");
    let m = c.symbol("m");
    let r = c.symbol("r");
    let original = c.add_(vec![c.div_(&m, &r), c.zoo()]);
    let expected = c.div_(&c.add_(vec![m, c.mul_(vec![c.zoo(), r.clone()])]), &r);
    for full in [false, true] {
        assert_eq!(c.apart(&original, Some(&x), full).unwrap(), expected);
    }
    // The rational algorithm's storage does not retarget public inference.
    assert!(c.construct_domain(&[c.zoo()]).unwrap().0.is_ex());
}

#[test]
fn opaque_nonfinite_algebraic_coefficients_keep_division_failure() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let third = c.div_(&c.one(), &c.int(3));
    let expressions = [
        c.pow_(&c.neg_(&c.oo()), &third),
        c.sub_(
            &c.special(crate::expr::Special::GoldenRatio),
            &c.div_(&x, &c.zero()),
        ),
    ];
    for expression in expressions {
        for full in [false, true] {
            assert!(matches!(c.apart(&expression, Some(&x), full),
                    Err(crate::Error::Polynomial(message))
                        if message.starts_with("PolynomialDivisionFailed:")));
        }
    }
}
