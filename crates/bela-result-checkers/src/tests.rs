use super::*;
use bela_core::Context;

#[test]
fn reconstructs_exact_polynomial_and_refutes_wrong_factor() {
    let c = Context::new();
    let x = c.symbol("x");
    let x2 = c.pow(&x, &c.integer(2)).unwrap();
    let f = c.sub(&x2, &c.one()).unwrap();
    let product = c
        .mul([
            c.sub(&x, &c.one()).unwrap(),
            c.add([x.clone(), c.one()]).unwrap(),
        ])
        .unwrap();
    assert!(matches!(
        check_factor(&f, &product),
        Verdict::ProvenByExactCheck { .. }
    ));
    let Verdict::Refuted {
        counterexample,
        obligation: "factor-reconstruction",
    } = check_factor(&f, &x2)
    else {
        panic!("wrong product accepted")
    };
    assert_eq!(counterexample.substitutions[0].0, x);
    assert_ne!(counterexample.left, counterexample.right);
    assert_eq!(counterexample.bits, None);
}

#[test]
fn differentiates_and_refutes_wrong_antiderivative() {
    let c = Context::new();
    let x = c.symbol("x");
    let x2 = c.pow(&x, &c.integer(2)).unwrap();
    let f = c.mul([c.integer(2), x.clone()]).unwrap();
    let primitive = c.add([x2.clone(), c.integer(7)]).unwrap();
    assert!(matches!(
        check_integrate(&f, &x, &primitive),
        Verdict::ProvenByExactCheck { .. }
    ));
    let Verdict::Refuted {
        counterexample,
        obligation: "antiderivative",
    } = check_integrate(&f, &x, &x)
    else {
        panic!("wrong primitive accepted")
    };
    assert_ne!(counterexample.left, counterexample.right);
}

#[test]
fn unsupported_domain_and_non_commutation_cannot_be_proved_by_identity() {
    let c = Context::new();
    let x = c.symbol("x");
    let inv = c.pow(&x, &c.integer(-1)).unwrap();
    assert!(matches!(
        check_factor(&inv, &inv),
        Verdict::CertifiedAtPoints { .. }
    ));
    assert!(matches!(
        check_integrate(&x, &x, &inv),
        Verdict::Refuted { .. }
    ));
    let a = c
        .symbol_with("a", &[(bela_core::assume::Fact::Commutative, false)])
        .unwrap();
    assert!(matches!(check_factor(&a, &a), Verdict::Unknown { .. }));
}

#[test]
fn log_antiderivative_checks_assumptions_and_keeps_dyadic_bounds() {
    use bela_core::assume::Fact;
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let inv = c.pow(&x, &c.integer(-1)).unwrap();
    let log = c.func(Func::Log, &[x.clone()]).unwrap();
    let verdict = check_integrate(&inv, &x, &log);
    let Verdict::CertifiedAtPoints { points, .. } = &verdict else {
        panic!("{verdict:?}")
    };
    assert_eq!(points.len(), 3);
    assert_eq!(verdict, check_integrate(&inv, &x, &log));
    for point in points {
        assert_eq!(
            bela_core::assume::ask(&point.substitutions[0].1, Fact::Positive),
            Some(true)
        );
        assert!(point.bits.is_some() && point.bounds.is_some());
    }
    let wrong = c.mul([c.integer(2), log]).unwrap();
    let Verdict::Refuted { counterexample, .. } = check_integrate(&inv, &x, &wrong) else {
        panic!("wrong logarithmic primitive accepted");
    };
    assert!(counterexample.bounds.is_some());
}

#[test]
fn roots_and_logs_reject_a_disjoint_real_domain() {
    use bela_core::assume::Fact;
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Negative, true)]).unwrap();
    let half = c.intern(Node::Number(Number::from_big_rational(
        num_rational::BigRational::new(1.into(), 2.into()),
    )));
    for expr in [
        c.intern(Node::Pow([x.clone(), half])),
        c.intern(Node::Func(Func::Log, vec![x.clone()].into_boxed_slice())),
    ] {
        assert_eq!(
            check_factor(&expr, &expr),
            Verdict::Unknown {
                reason: "no admissible points on a supported real branch"
            }
        );
    }
}
