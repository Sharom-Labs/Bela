use super::*;
use crate::Error;
use crate::expr::Context;
use crate::expr::Special;

#[test]
fn nonfinite_partial_fraction_denominators_reach_actual_conversion() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let quadratic = c.pow_(&x, &c.int(2));
    for (factor, with_sum) in [
        (c.oo(), false),
        (c.neg_(&c.oo()), false),
        (c.mul_(vec![c.neg_(&c.oo()), y]), true),
    ] {
        let f = c.div_(
            &quadratic,
            &c.add2_(&c.one(), &c.mul_(vec![factor, x.clone()])),
        );
        let expressions = if with_sum {
            vec![f.clone(), c.add2_(&f, &x)]
        } else {
            vec![f]
        };
        for expression in expressions {
            let result = c.apart(&expression, Some(&x), false);
            assert!(
                matches!(result, Err(Error::Polynomial(ref message))
                    if message.starts_with("CoercionFailed:")),
                "{expression}: {result:?}"
            );
        }
    }
}

#[test]
fn formal_storage_is_scoped_validation_not_a_new_field_or_primitive() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let t = c.symbol("t");
    let f = c.mul_(vec![c.oo(), x.clone()]);
    let original = c.poly_new(&f, std::slice::from_ref(&x), None).unwrap();
    assert!(original.dom.is_ex());
    assert!(
        c.formal_coefficient_validation(std::slice::from_ref(&original), false)
            .unwrap()
            .is_none()
    );
    let opaque = c.mul_(vec![
        c.add2_(
            &t,
            &c.mul_(vec![c.oo(), c.func_(crate::Func::Sin, vec![t.clone()])]),
        ),
        x.clone(),
    ]);
    let opaque = c.poly_new(&opaque, &[x], None).unwrap();
    let result: std::result::Result<(), Error> = validate_coefficient_algorithm(|| {
        let represented = c
            .formal_coefficient_validation(std::slice::from_ref(&original), false)
            .unwrap()
            .unwrap();
        assert!(matches!(represented[0].dom, Dom::Poly(_)));
        assert!(original.dom.is_ex());
        assert_eq!(c.poly_terms(&original), c.poly_terms(&represented[0]));
        assert!(
            c.formal_coefficient_validation(&[opaque], false)
                .unwrap()
                .is_none()
        );
        Ok(c.nan()) // A successful diagnostic value must be discarded.
    });
    assert_eq!(result, Ok(()));
    assert!(!coefficient_validation_active());
}

#[test]
fn finite_and_symbolic_ground_coefficients_keep_their_domains() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let t = c.symbol("t");
    for coefficient in [
        c.int(7),
        c.mul_(vec![c.int(3), c.special(Special::ImaginaryUnit)]),
        c.add2_(&c.int(2), &c.special(Special::ImaginaryUnit)),
        t.clone(),
        c.func_(crate::Func::Sin, vec![t]),
        c.oo(),
    ] {
        let p = c
            .poly_new(
                &c.mul_(vec![coefficient, x.clone()]),
                std::slice::from_ref(&x),
                None,
            )
            .unwrap();
        let domain = p.dom.clone();
        let coefficients = c.poly_all_coeffs(&p).unwrap();
        c.require_finite_complex_ground(&p).unwrap();
        assert_eq!(p.dom, domain);
        assert_eq!(c.poly_all_coeffs(&p).unwrap(), coefficients);
    }
}
