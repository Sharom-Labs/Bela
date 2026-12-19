use super::*;
use crate::expr::Context;

#[test]
fn real_error_inverse_pairs() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for (f, inv, rhs) in [
        (Func::Erf, Func::Erfinv, c.rational(1, 2).unwrap()),
        (Func::Erfinv, Func::Erf, c.int(2)),
        (Func::Erfc, Func::Erfcinv, c.one()),
        (Func::Erfcinv, Func::Erfc, c.int(2)),
    ] {
        let fx = c.func(f, std::slice::from_ref(&x)).unwrap();
        let expected = c.func(inv, std::slice::from_ref(&rhs)).unwrap();
        let expected = c.finite_set(vec![expected], true).unwrap();
        assert_eq!(
            c.invert_real(&fx, &rhs, &x).unwrap(),
            (x.clone(), expected.clone())
        );
        assert_eq!(
            c.solveset_reals(&c.sub(&fx, &rhs).unwrap(), &x).unwrap(),
            expected
        );
        // SymPy 1.14's _invert_complex inverts these too.
        assert_eq!(
            c.invert_complex(&fx, &rhs, &x, &c.complexes()).unwrap(),
            (x.clone(), expected)
        );
    }
}

#[test]
fn real_error_inverse_endpoints_and_affine() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for (f, rhs) in [
        (Func::Erf, -1),
        (Func::Erf, 1),
        (Func::Erfc, 0),
        (Func::Erfc, 2),
    ] {
        let fx = c.func(f, std::slice::from_ref(&x)).unwrap();
        assert_eq!(
            c.solveset_reals(&c.sub(&fx, &c.int(rhs)).unwrap(), &x)
                .unwrap(),
            c.empty_set()
        );
    }
    let arg = c
        .sub(&c.mul([c.int(2), x.clone()]).unwrap(), &c.one())
        .unwrap();
    let fx = c.func(Func::Erf, &[arg]).unwrap();
    let half = c.rational(1, 2).unwrap();
    let root = c.func(Func::Erfinv, std::slice::from_ref(&half)).unwrap();
    let root = c.div(&c.add([c.one(), root]).unwrap(), &c.int(2)).unwrap();
    assert_eq!(
        c.solveset_reals(&c.sub(&fx, &half).unwrap(), &x).unwrap(),
        c.finite_set(vec![root], true).unwrap()
    );
}

#[test]
fn real_error_inverse_symbolic_and_domains() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let a = c.symbol("a");
    for (f, inv) in [
        (Func::Erf, Func::Erfinv),
        (Func::Erfc, Func::Erfcinv),
        (Func::Erfinv, Func::Erf),
        (Func::Erfcinv, Func::Erfc),
    ] {
        let fx = c.func(f, std::slice::from_ref(&x)).unwrap();
        let target = c.func(inv, std::slice::from_ref(&a)).unwrap();
        let expected = c
            .intersect2(&c.reals(), &c.finite_set(vec![target], true).unwrap())
            .unwrap();
        assert_eq!(c.invert_real(&fx, &a, &x).unwrap(), (x.clone(), expected));
    }
    let erf = c.func(Func::Erf, std::slice::from_ref(&x)).unwrap();
    let half = c.rational(1, 2).unwrap();
    let eq = c.sub(&erf, &half).unwrap();
    let negative = c.interval(&c.int(-2), &c.zero(), false, false).unwrap();
    assert_eq!(c.solveset(&eq, &x, &negative).unwrap(), c.empty_set());
    // A rational transformation cannot retain a root at a pole.
    let at_one = c.func(Func::Erf, &[c.one()]).unwrap();
    let eq = c
        .div(
            &c.sub(&erf, &at_one).unwrap(),
            &c.sub(&x, &c.one()).unwrap(),
        )
        .unwrap();
    assert_eq!(c.solveset_reals(&eq, &x).unwrap(), c.empty_set());
    let inv_x = c.div(&c.one(), &x).unwrap();
    let eq = c.func(Func::Erf, &[inv_x]).unwrap();
    assert_eq!(c.solveset_reals(&eq, &x).unwrap(), c.empty_set());
}

#[test]
fn real_error_inverse_numeric_errors_and_low_level_fallback() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let erf = c.func(Func::Erf, std::slice::from_ref(&x)).unwrap();
    for rhs in [
        c.int(2),
        c.int(-2),
        c.rational(3, 2).unwrap(),
        c.imaginary_unit(),
        c.oo(),
        c.neg_oo(),
    ] {
        assert!(
            matches!(c.invert_real(&erf, &rhs, &x), Err(Error::InvalidArgument(s))
                if s == "erfinv(x) is defined only for -1 <= x <= 1")
        );
        let ys = c.finite_set(vec![rhs.clone()], true).unwrap();
        // The low-level inverter does not intersect its answer with Reals.
        let inv = c.func(Func::Erfinv, &[rhs]).unwrap();
        assert_eq!(
            c.invert_real_pub(&erf, &ys, &x).unwrap(),
            (x.clone(), c.finite_set(vec![inv], true).unwrap())
        );
    }
    for domain in [c.empty_set(), c.finite_set(vec![c.zero()], true).unwrap()] {
        assert_eq!(
            c.invert_dom(&erf, &c.int(2), &x, &domain).unwrap(),
            (x.clone(), c.empty_set())
        );
    }
    // An unknown symbolic candidate must not be rejected for containing
    // a numeric inverse whose own real membership is unknown.
    let a = c.symbol("a");
    let arg = c.add([x.clone(), a.clone()]).unwrap();
    let fx = c.func(Func::Erf, &[arg]).unwrap();
    assert!(c.invert_real(&fx, &c.int(2), &x).is_ok());
    // Unsuitable input retains the existing validation error.
    assert!(matches!(
        c.invert_real(&erf, &x, &x),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn real_error_inverse_composite_membership() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let erf = c.func(Func::Erf, std::slice::from_ref(&x)).unwrap();
    let negative = c.interval(&c.int(-2), &c.int(-1), false, false).unwrap();
    let positive = c.interval(&c.one(), &c.int(2), false, false).unwrap();
    let zero = c.finite_set(vec![c.zero()], true).unwrap();
    let intervals = c.set_union(vec![negative.clone(), positive], true).unwrap();
    let punctured = c.set_complement(&c.reals(), &zero, true).unwrap();
    let mixed = c
        .set_union(vec![negative, c.set_singleton(Compound::Integers)], true)
        .unwrap();
    for domain in [&intervals, &punctured, &mixed] {
        assert!(matches!(c.invert_dom(&erf, &c.int(2), &x, domain),
                Err(Error::InvalidArgument(s)) if s == "erfinv(x) is defined only for -1 <= x <= 1"));
    }
    let half = c.rational(1, 2).unwrap();
    let inv_half = c.func(Func::Erfinv, std::slice::from_ref(&half)).unwrap();
    assert_eq!(
        c.solveset(&c.sub(&erf, &half).unwrap(), &x, &intervals)
            .unwrap(),
        c.empty_set()
    );
    assert_eq!(
        c.solveset(&c.sub(&erf, &half).unwrap(), &x, &punctured)
            .unwrap(),
        c.finite_set(vec![inv_half], true).unwrap()
    );
    // A raw union exercises constituent handling even if the zero point
    // could have been absorbed by canonicalization. Its intersection with
    // the numeric inverse is empty, so only the discrete predicate remains.
    for kind in [Compound::Integers, Compound::Rationals, Compound::Naturals] {
        let discrete = c.set_singleton(kind);
        let domain = c.set_union(vec![discrete, zero.clone()], false).unwrap();
        assert!(c.invert_dom(&erf, &c.int(2), &x, &domain).is_ok());
    }
    let empty = c
        .set_union(vec![c.empty_set(), c.empty_set()], false)
        .unwrap();
    assert_eq!(
        c.invert_dom(&erf, &c.int(2), &x, &empty).unwrap(),
        (x, c.empty_set())
    );
}
