use super::*;

#[test]
fn solution_checks_residual_conditions_and_exact_multiplicity() {
    let c = Context::new();
    let x = c.symbol("x");
    let d = c.sub(&x, &c.one()).unwrap();
    let p = c.pow(&d, &c.integer(3)).unwrap();
    assert!(matches!(
        check_solve(&p, &x, &c.one(), &[Condition::Positive(&x)], Some(3)),
        Verdict::ProvenByExactCheck { .. }
    ));
    for (candidate, conditions, order, expected) in [
        (c.zero(), vec![], None, "solution-residual"),
        (
            c.one(),
            vec![Condition::Nonzero(&d)],
            None,
            "condition-must-be-nonzero",
        ),
        (
            c.one(),
            vec![],
            Some(2),
            "multiplicity-derivative-must-be-nonzero",
        ),
        (
            c.one(),
            vec![],
            Some(4),
            "multiplicity-derivative-must-be-zero",
        ),
    ] {
        assert!(
            matches!(check_solve(&p, &x, &candidate, &conditions, order), Verdict::Refuted { obligation, .. } if obligation == expected)
        );
    }
    let parameter = c.symbol("a");
    assert!(matches!(
        check_solve(&p, &x, &c.one(), &[Condition::Positive(&parameter)], None),
        Verdict::Unknown { .. }
    ));
}

#[test]
fn ode_replaces_multiple_jets_and_checks_derivative_initial_conditions() {
    let c = Context::new();
    let x = c.symbol("x");
    let jet = [c.symbol("y"), c.symbol("dy"), c.symbol("ddy")];
    let residual = c.sub(&jet[2], &c.integer(2)).unwrap();
    let candidate = c.pow(&x, &c.integer(2)).unwrap();
    let zero = c.zero();
    let one = c.one();
    let good = InitialCondition {
        order: 1,
        at: &zero,
        value: &zero,
    };
    let bad = InitialCondition {
        order: 1,
        at: &zero,
        value: &one,
    };
    assert!(matches!(
        check_dsolve(&residual, &x, &jet, &candidate, &[good]),
        Verdict::ProvenByExactCheck { .. }
    ));
    assert!(
        matches!(check_dsolve(&residual, &x, &jet, &candidate, &[bad]), Verdict::Refuted { obligation: "initial-condition", counterexample } if counterexample.substitutions == vec![(x.clone(), zero)])
    );
    assert!(matches!(
        check_dsolve(&residual, &x, &jet, &x, &[]),
        Verdict::Refuted {
            obligation: "ode-residual",
            ..
        }
    ));
    let residual = c.sub(&jet[1], &jet[0]).unwrap();
    let exp = c
        .func(bela_core::Func::Exp, std::slice::from_ref(&x))
        .unwrap();
    assert!(matches!(
        check_dsolve(&residual, &x, &jet[..2], &exp, &[]),
        Verdict::ProvenByExactCheck { .. }
    ));
    assert!(matches!(
        check_dsolve(&residual, &x, &jet[..2], &jet[0], &[]),
        Verdict::Unknown { .. }
    ));
}

#[test]
fn closed_algebraic_solution_and_transcendental_side_conditions() {
    use bela_core::Func;
    let c = Context::new();
    let x = c.symbol("x");
    let two = c.integer(2);
    let half = as_expr(&c, Q::new(1.into(), 2.into()));
    let root = c.raw_pow(&two, &half);
    let residual = c.sub(&c.pow(&x, &two).unwrap(), &two).unwrap();
    let log = c.func(Func::Log, std::slice::from_ref(&x)).unwrap();
    assert!(matches!(
        check_solve(&residual, &x, &root, &[Condition::Positive(&log)], None),
        Verdict::CertifiedAtPoints {
            predicate: PointPredicate::SolutionResidualAndConditions,
            ..
        }
    ));
    assert!(matches!(
        check_solve(&residual, &x, &c.integer(3), &[Condition::Zero(&log)], None),
        Verdict::Refuted {
            obligation: "condition-must-be-zero",
            ..
        }
    ));
    let sin = c.func(Func::Sin, std::slice::from_ref(&x)).unwrap();
    assert!(matches!(check_solve(&sin, &x, &root, &[], None),
            Verdict::Refuted { obligation: "solution-residual", counterexample } if counterexample.bounds.is_some()));
}

#[test]
fn ode_checks_real_branch_and_initial_value_without_erasing_domain() {
    use bela_core::Func;
    let c = Context::new();
    let x = c.symbol("x");
    let jet = [c.symbol("y"), c.symbol("dy")];
    let residual = c
        .sub(&c.mul([x.clone(), jet[1].clone()]).unwrap(), &c.one())
        .unwrap();
    let log = c.func(Func::Log, std::slice::from_ref(&x)).unwrap();
    let one = c.one();
    let zero = c.zero();
    let minus = c.integer(-1);
    let initial = |at, value| InitialCondition {
        order: 0,
        at,
        value,
    };
    assert!(matches!(
        check_dsolve(&residual, &x, &jet, &log, &[initial(&one, &zero)]),
        Verdict::CertifiedAtPoints { .. }
    ));
    assert!(matches!(
        check_dsolve(&residual, &x, &jet, &log, &[initial(&one, &one)]),
        Verdict::Refuted {
            obligation: "initial-condition",
            ..
        }
    ));
    assert!(matches!(
        check_dsolve(&residual, &x, &jet, &log, &[initial(&minus, &zero)]),
        Verdict::Unknown { .. }
    ));
    assert!(matches!(
        check_dsolve(&jet[0], &x, &jet, &log, &[]),
        Verdict::Unknown {
            reason: "highest declared ODE derivative is missing from the residual"
        }
    ));
}

#[test]
fn declared_domain_facts_are_read_not_refused() {
    use bela_core::assume::Fact;
    let c = Context::new();
    let symbol = |facts: &[(Fact, bool)]| c.symbol_with("x", facts).unwrap();
    // Native symbols declare their domain: complex numbers stay unrestricted.
    let complex = symbol(&[(Fact::Complex, true), (Fact::Finite, true)]);
    let real = symbol(&[(Fact::Real, true), (Fact::Finite, true)]);
    assert_eq!(solving_domain(&c.symbol("x")), Some(SolvingDomain::Complex));
    assert_eq!(solving_domain(&complex), Some(SolvingDomain::Complex));
    assert_eq!(solving_domain(&real), Some(SolvingDomain::Real));
    for restricted in [
        symbol(&[(Fact::Positive, true)]),
        symbol(&[(Fact::Integer, true)]),
        symbol(&[(Fact::Imaginary, false)]),
    ] {
        assert_eq!(solving_domain(&restricted), None);
    }
    // 2*x - 4 has the complete root set {2} over the complex numbers.
    let linear = |x: &Expr| {
        c.sub(&c.mul([c.integer(2), x.clone()]).unwrap(), &c.integer(4))
            .unwrap()
    };
    assert!(matches!(
        check_solve_set(&linear(&complex), &complex, &[c.integer(2)]),
        Verdict::Complete { .. }
    ));
    // A real symbol's root set is checked over the reals.
    let square = |x: &Expr| {
        c.sub(&c.pow(x, &c.integer(2)).unwrap(), &c.integer(4))
            .unwrap()
    };
    let roots = [c.integer(-2), c.integer(2)];
    assert!(matches!(
        check_scalar_solveset(&square(&real), &real, &roots, true),
        Verdict::Complete { .. }
    ));
    // Omitting a root never certifies completeness.
    assert!(!matches!(
        check_solve_set(&square(&complex), &complex, &roots[..1]),
        Verdict::Complete { .. }
    ));
}

#[test]
fn symbolic_affine_completeness_requires_a_nonzero_slope_and_the_correct_root() {
    let c = Context::new();
    let x = c.symbol("x");
    let b = c.symbol_with("b", &[(Fact::Complex, true)]).unwrap();
    let a = c.symbol_with("a", &[(Fact::Positive, true)]).unwrap();
    let equation = |a: &Expr| c.sub(&c.mul([a.clone(), x.clone()]).unwrap(), &b).unwrap();
    let root = |a: &Expr| c.div(&b, a).unwrap();
    assert!(matches!(
        check_solve_set(&equation(&a), &x, &[root(&a)]),
        Verdict::Complete { .. }
    ));
    assert!(!matches!(
        check_solve_set(&equation(&a), &x, &[c.neg(&root(&a)).unwrap()]),
        Verdict::Complete { .. } | Verdict::ProvenByExactCheck { .. }
    ));
    let a = c.symbol_with("a", &[(Fact::Complex, true)]).unwrap();
    assert!(!matches!(
        check_solve_set(&equation(&a), &x, &[root(&a)]),
        Verdict::Complete { .. } | Verdict::ProvenByExactCheck { .. }
    ));
}
