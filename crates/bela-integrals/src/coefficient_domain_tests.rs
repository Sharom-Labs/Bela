//! Coefficient-domain validation (`polys::coefficient_domain`) reached
//! through integration.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::CoefficientDomainContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::Error;
use crate::expr::{Context, Special};
use bela_polys::domain::Dom;
use bela_polytools::poly::expr_to_coef;

#[test]
fn ex_storage_does_not_certify_finite_complex_polynomial_arithmetic() {
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let imaginary = c.special(Special::ImaginaryUnit);
    for real in [c.zero(), c.one(), c.int(-3)] {
        for sign in [1, -1] {
            let coefficient = c.add2_(&real, &c.mul_(vec![c.int(sign), c.oo(), imaginary.clone()]));
            for degree in [0, 1, 4] {
                let p = c
                    .poly_new(
                        &c.mul_(vec![coefficient.clone(), c.pow_(&x, &c.int(degree))]),
                        std::slice::from_ref(&x),
                        None,
                    )
                    .unwrap();
                assert!(p.dom.is_ex());
                let expected = expr_to_coef(&coefficient, &Dom::CC(53)).unwrap_err();
                assert!(matches!(expected, Error::Type(_)));
                assert_eq!(c.require_finite_complex_ground(&p), Err(expected.clone()));
                let expression = c.poly_as_expr(&p);
                assert_eq!(c.apart(&expression, Some(&x), false), Err(expected.clone()));
                if degree > 0 {
                    let kw = crate::integral::EvalKw::default_kw(crate::Conds::Piecewise);
                    assert_eq!(c.eval_integral(&expression, &x, &kw), Err(expected));
                }
                // Validation cannot mutate inference or stored coefficients.
                assert!(p.dom.is_ex());
                assert_eq!(c.poly_all_coeffs(&p).unwrap()[0], coefficient);
            }
        }
    }
}

#[test]
fn zero_base_exponentials_reach_the_original_risch_remainder_validation() {
    use crate::risch::{RischError, integrate};
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    for exponent in [x.clone(), c.add2_(&x, &c.one()), c.div_(&c.one(), &x)] {
        let f = c.pow_(&c.zero(), &exponent);
        let result = integrate::risch_integrate_separate(
            &c,
            &f,
            &x,
            None,
            &integrate::RischOptions::default(),
        );
        assert!(
            matches!(result,
                Err(RischError::Err(Error::Attribute(ref message)))
                    if message == "'NaN' object has no attribute 'function'"
            ),
            "{f}: {result:?}"
        );
    }
}

#[test]
#[ignore = "nightly: eight end-to-end integrals exhaust recursion to check the original errors"]
fn nonfinite_heurisch_splitters_preserve_their_real_recursive_validation() {
    use crate::expr::Func;
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    for infinity in [c.oo(), c.neg_(&c.oo())] {
        for function in [Func::Sin, Func::Cos, Func::Exp, Func::ExpPolar] {
            let expression = c.func_(function, vec![c.div_(&infinity, &x)]);
            let integral = c.integral_indef(&expression, &x).unwrap();
            let result = c.integral_doit(&integral, &Default::default());
            assert!(
                matches!(result, Err(ref e) if crate::recursion::is_recursion_error(e)),
                "{expression}: {result:?}"
            );
            crate::take_deferred_error();
        }
    }
}

#[test]
#[ignore = "nightly: the full nonfinite-function matrix intentionally reaches the recursion limit"]
fn mixed_nonfinite_functions_reach_their_original_validation_stages() {
    use crate::{Func, assume::Fact};
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let reciprocal = c.div_(&c.one(), &x);
    let logarithm = c.func_(Func::Log, vec![c.zero(), x.clone()]);
    let base_log = c.func_(
        Func::Log,
        vec![
            c.pow_(&x, &c.rational(1, 3).unwrap()),
            c.mul_(vec![x.clone(), c.zoo()]),
        ],
    );
    let r = c.symbol_with("r", &[(Fact::Real, true)]).unwrap();
    let o = c.symbol_with("o", &[(Fact::Odd, true)]).unwrap();
    let k = c.symbol_with("k", &[(Fact::Integer, true)]).unwrap();
    let campaign = c.func_(
        Func::Log,
        vec![c.add2_(
            &c.div_(
                &c.mul_(vec![c.float(-2.5), o, x.clone()]),
                &c.func_(Func::Log, vec![c.one()]),
            ),
            &c.div_(&c.pow_(&x, &c.int(2)), &k),
        )],
    );
    let cases = vec![
        (
            c.func_(Func::Besseli, vec![c.zero(), c.div_(&c.oo(), &x)]),
            "recursion",
        ),
        (
            c.func_(Func::Binomial, vec![c.div_(&c.zoo(), &x), x.clone()]),
            "recursion",
        ),
        (
            c.func_(Func::ChebyshevT, vec![c.zoo(), reciprocal]),
            "recursion",
        ),
        (c.pow_(&x, &c.div_(&c.zoo(), &x)), "recursion"),
        (c.func_(Func::Sinh, vec![logarithm]), "recursion"),
        (base_log, "recursion"),
        (
            c.func_(Func::Log, vec![c.add2_(&x, &c.mul_(vec![r, c.oo()]))]),
            "value",
        ),
        (campaign, "type"),
    ];
    let mut failures = Vec::new();
    for (expression, expected) in cases {
        let integral = c.integral_indef(&expression, &x).unwrap();
        let result = c.integral_doit(&integral, &Default::default());
        let good = match (&result, expected) {
            (Err(e), "recursion") => crate::recursion::is_recursion_error(e),
            (Err(Error::InvalidArgument(_)), "value") => true,
            (Err(Error::Type(_)), "type") => true,
            _ => false,
        };
        crate::take_deferred_error();
        if !good {
            failures.push(format!("{expression}: {result:?}; expected {expected}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn inexact_formal_storage_does_not_introduce_a_division_regression() {
    crate::install();
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let base = c.mul_(vec![
        c.add2_(&c.mul_(vec![c.int(2), x.clone()]), &c.float(-2.5)),
        c.func_(crate::Func::Cos, vec![c.int(-1)]),
    ]);
    let f = c.pow_(&base, &c.oo());
    let integral = c.integral_indef(&f, &x).unwrap();
    assert_eq!(c.integral_doit(&integral, &Default::default()), Ok(c.nan()));
}
