//! Kernel unit tests of `bela_core::calculus` that reach subsystems through
//! kernel hooks (simplify, the solvers, summation): they run here, with
//! every subsystem installed, since a kernel unit test cannot depend on
//! the subsystem crates.
#![allow(unused_imports)]
use bela_sets::prelude::CalculusSingularitiesContext as _;

fn install() {
    bela_engine::install_all();
}

/// From `crates/bela-core/src/calculus/zero_power_domain_tests.rs`.
mod calculus_zero_power_domain_tests {
    use super::install;
    use bela_core::assume::Fact;
    use bela_core::error::Error;
    use bela_core::expr::{Context, Expr, Func, Special};
    use bela_core::*;
    #[allow(unused_imports)]
    use bela_sets::prelude::*;

    #[test]
    fn clipping_precedes_relative_continuity_and_keeps_isolated_points() {
        install();
        let c = Context::new();
        let x = c.symbol("renamed");
        let p = c.pow_(&c.zero(), &x);
        let left = c.interval(&c.int(-2), &c.zero(), false, false).unwrap();
        let singleton = c.finite_set(vec![c.zero()], true).unwrap();
        assert_eq!(c.continuous_domain(&p, &x, &left).unwrap(), singleton);
        let right = c.interval(&c.one(), &c.int(3), false, false).unwrap();
        let domain = c.union2(&left, &right).unwrap();
        assert_eq!(
            c.continuous_domain(&p, &x, &domain).unwrap(),
            c.union2(&singleton, &right).unwrap()
        );
    }

    #[test]
    fn complete_zero_power_domains_and_original_holes() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let p = c.pow_(&c.zero(), &x);
        let cd = |f: &Expr| c.continuous_domain(f, &x, &c.reals()).unwrap();
        let positive = c.interval(&c.zero(), &c.oo(), true, true).unwrap();
        assert_eq!(cd(&p), positive);
        let square = c.pow_(&c.zero(), &c.pow_(&x, &c.int(2)));
        let punctured = c
            .set_complement(
                &c.reals(),
                &c.finite_set(vec![c.zero()], true).unwrap(),
                true,
            )
            .unwrap();
        assert_eq!(cd(&square), punctured);
        let negative_square = c.pow_(&c.zero(), &c.neg_(&c.pow_(&x, &c.int(2))));
        assert_eq!(
            cd(&negative_square),
            c.finite_set(vec![c.zero()], true).unwrap()
        );
        let closed = c.interval(&c.zero(), &c.oo(), false, true).unwrap();
        assert_eq!(cd(&c.mul([x.clone(), p.clone()]).unwrap()), closed);
        let angle = c
            .mul([c.int(2), c.special(Special::Pi), p.clone()])
            .unwrap();
        assert_eq!(cd(&c.func(Func::Cos, &[angle]).unwrap()), closed);
        let reciprocal = c.pow_(&c.add([c.one(), p]).unwrap(), &c.int(-1));
        assert_eq!(cd(&reciprocal), punctured);
        let shifted = c.pow_(&c.zero(), &c.add([x.clone(), c.one()]).unwrap());
        let quotient = c.div_(&shifted, &c.sub(&x, &c.int(2)).unwrap());
        let expected = c
            .set_union(
                vec![
                    c.interval(&c.int(-1), &c.int(2), true, true).unwrap(),
                    c.interval(&c.int(2), &c.oo(), true, true).unwrap(),
                ],
                true,
            )
            .unwrap();
        assert_eq!(cd(&quotient), expected);
        assert_eq!(c.subs(&quotient, &x, &c.int(2)).unwrap(), c.nan());
    }

    #[test]
    fn real_parameter_boundaries_preserve_exact_dummy_identities() {
        install();
        let c = Context::new();
        let x = c.dummy(Some("same"), &[], None).unwrap();
        let a = c.dummy(Some("same"), &[(Fact::Real, true)], None).unwrap();
        let t = c.sub(&x, &a).unwrap();
        let f = c.pow_(&c.zero(), &c.pow_(&t, &c.int(2)));
        let expected = c
            .union2(
                &c.interval(&c.neg_(&c.oo()), &a, true, true).unwrap(),
                &c.interval(&a, &c.oo(), true, true).unwrap(),
            )
            .unwrap();
        let result = c.continuous_domain(&f, &x, &c.reals()).unwrap();
        assert_eq!(result, expected);
        assert_eq!(c.free_symbols(&result), c.free_symbols(&a));
        let scale = c.symbol_with("scale", &[(Fact::Positive, true)]).unwrap();
        let f = c.pow_(&c.zero(), &c.mul([scale, t]).unwrap());
        assert_eq!(
            c.continuous_domain(&f, &x, &c.reals()).unwrap(),
            c.interval(&a, &c.oo(), true, true).unwrap()
        );
        let other = Context::new();
        assert_eq!(
            other.continuous_domain(&f, &x, &c.reals()),
            Err(Error::ContextMismatch)
        );
        assert_eq!(
            other.continuous_domain(&f, &x, &other.reals()),
            Err(Error::ContextMismatch)
        );
        assert_eq!(
            c.continuous_domain(&f, &other.symbol("same"), &c.reals()),
            Err(Error::ContextMismatch)
        );
    }

    #[test]
    fn polynomial_sign_cells_and_singularities_are_not_interval_hulls() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let e = c.sub(&c.one(), &c.pow_(&x, &c.int(2))).unwrap();
        let f = c.pow_(&c.zero(), &e);
        let inside = c.interval(&c.int(-1), &c.one(), true, true).unwrap();
        assert_eq!(c.continuous_domain(&f, &x, &c.reals()).unwrap(), inside);
        let outside = c
            .set_union(
                vec![
                    c.interval(&c.neg_(&c.oo()), &c.int(-1), true, true)
                        .unwrap(),
                    c.interval(&c.one(), &c.oo(), true, true).unwrap(),
                ],
                true,
            )
            .unwrap();
        assert_eq!(c.singularities(&f, &x, &c.reals()).unwrap(), outside);
        let left = c.interval(&c.int(-2), &c.zero(), false, false).unwrap();
        assert_eq!(
            c.singularities(&c.pow_(&c.zero(), &x), &x, &left).unwrap(),
            c.interval(&c.int(-2), &c.zero(), false, true).unwrap()
        );
    }

    #[test]
    fn variable_exponent_obstructions_and_unsupported_topology() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let base = c.sub(&x, &c.int(2)).unwrap();
        let f = c.pow_(&base, &c.sub(&c.one(), &x).unwrap());
        assert_eq!(
            c.singularities(&f, &x, &c.reals()).unwrap(),
            c.finite_set(vec![c.int(2)], true).unwrap()
        );
        assert_eq!(
            c.continuous_domain(&f, &x, &c.reals()).unwrap(),
            c.interval(&c.int(2), &c.oo(), true, true).unwrap()
        );
        let floor = c.func(Func::Floor, std::slice::from_ref(&x)).unwrap();
        let f = c.pow_(&c.zero(), &c.add([floor, c.int(2)]).unwrap());
        assert!(matches!(
            c.continuous_domain(&f, &x, &c.reals()),
            Err(Error::NotImplemented(_))
        ));
    }
}
