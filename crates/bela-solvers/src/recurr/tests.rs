use super::*;
use crate::Context;
fn residual(c: &Context, coeffs: &[Expr], f: &Expr, n: &Expr, y: &Expr) {
    let mut lhs = c.neg_(f);
    for (i, a) in coeffs.iter().enumerate() {
        lhs = c.add_(vec![
            lhs,
            c.mul_(vec![a.clone(), c.rec_shift(y, n, i as i64).unwrap()]),
        ]);
    }
    assert!(
        c.rec_simplify(&lhs).unwrap().is_zero(),
        "{}",
        crate::display::to_str(&lhs)
    );
}
#[test]
fn polynomial_degree_and_parameters() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let coeffs = [c.int(-1), c.one()];
    let f = c.pow_(&n, &c.int(8));
    let (sol, cs) = c.rsolve_poly(&coeffs, &f, &n, 7).unwrap().unwrap();
    assert_eq!(cs, vec![c.symbol("C7")]);
    residual(&c, &coeffs, &f, &n, &sol);
    let coeffs = [c.int(-1), c.int(3), c.int(-3), c.one()];
    let (_, cs) = c.rsolve_poly(&coeffs, &c.zero(), &n, 0).unwrap().unwrap();
    assert_eq!(cs.len(), 3);
}
#[test]
fn rational_universal_denominator() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let coeffs = [c.neg_(&n), c.add_(vec![n.clone(), c.one()])];
    let (sol, cs) = c.rsolve_ratio(&coeffs, &c.zero(), &n).unwrap().unwrap();
    assert_eq!(sol, c.div_(&c.symbol("C0"), &n));
    assert_eq!(cs.len(), 1);
    residual(&c, &coeffs, &c.zero(), &n, &sol);
}
#[test]
fn hyper_factorial_and_repeated_roots() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let coeffs = [c.neg_(&c.add_(vec![n.clone(), c.one()])), c.one()];
    let (sol, cs) = c.rsolve_hyper(&coeffs, &c.zero(), &n).unwrap().unwrap();
    assert_eq!(cs.len(), 1);
    residual(&c, &coeffs, &c.zero(), &n, &sol);
    let coeffs = [c.one(), c.int(-2), c.one()];
    let (sol, cs) = c.rsolve_hyper(&coeffs, &c.zero(), &n).unwrap().unwrap();
    assert_eq!(cs.len(), 2);
    residual(&c, &coeffs, &c.zero(), &n, &sol);
    let coeffs = [c.int(-1), c.one()];
    let f = c.add_(vec![c.pow_(&c.int(2), &n), c.pow_(&c.int(3), &n)]);
    let (sol, _) = c.rsolve_hyper(&coeffs, &f, &n).unwrap().unwrap();
    residual(&c, &coeffs, &f, &n, &sol);
}
#[test]
fn inconsistent_ansatz_and_order_zero() {
    crate::test_support::install_subsystems();
    // Intentional dialect difference:
    // docs/known-differences/rsolve-poly-returns-inconsistent-free-ansatz.md
    let c = Context::new();
    let n = c.symbol("n");
    let coeffs = [c.int(-1), c.add_(vec![n.clone(), c.one()])];
    let f = c.pow_(&n, &c.int(2));
    assert!(c.rsolve_poly(&coeffs, &f, &n, 0).unwrap().is_none());
    let (sol, cs) = c.rsolve_hyper(&[c.one()], &c.zero(), &n).unwrap().unwrap();
    assert!(sol.is_zero() && cs.is_empty());
    assert!(matches!(
        c.rsolve_hyper(&[], &c.zero(), &n),
        Err(Error::Index(_))
    ));
}
#[test]
fn public_negative_shifts_and_initial_conditions() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let h = crate::function::FunctionHead::undefined("y", &[]).unwrap();
    let y = c.apply(&h, std::slice::from_ref(&n)).unwrap();
    let ym = c.rec_shift(&y, &n, -1).unwrap();
    let f = c.sub_(&c.sub_(&y, &ym), &c.int(2));
    let sol = c.rsolve(&f, &y, &[(c.zero(), c.one())]).unwrap().unwrap();
    assert_eq!(
        sol,
        c.add_(vec![c.one(), c.mul_(vec![c.int(2), n.clone()])])
    );
    assert_eq!(
        c.rsolve(&f, &y, &[(c.zero(), c.one()), (c.one(), c.int(9))])
            .unwrap(),
        None
    );
}
#[test]
fn no_hypergeometric_basis_does_not_erase_nonzero_initial_values() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let h = crate::function::FunctionHead::undefined("f", &[]).unwrap();
    let y = c.apply(&h, std::slice::from_ref(&n)).unwrap();
    let next = c.rec_shift(&y, &n, 1).unwrap();
    let later = c.rec_shift(&y, &n, 2).unwrap();
    let equation = c.sub_(
        &c.add_(vec![later, y.clone()]),
        &c.mul_(vec![c.int(2), n, next]),
    );
    assert_eq!(
        c.rsolve(&equation, &y, &[(c.zero(), c.one()), (c.one(), c.zero())])
            .unwrap(),
        None
    );
    // Zero is a solution when it actually has the requested initial values.
    assert_eq!(
        c.rsolve(&equation, &y, &[(c.zero(), c.zero()), (c.one(), c.zero())])
            .unwrap(),
        Some(c.zero())
    );
}

#[test]
fn rational_candidate_cannot_hide_an_inconsistent_later_equation() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let h = crate::function::FunctionHead::undefined("f", &[]).unwrap();
    let y = c.apply(&h, std::slice::from_ref(&n)).unwrap();
    let shifted = |offset| c.add_(vec![n.clone(), c.int(offset)]);
    let delta = c.sub_(&c.rec_shift(&y, &n, 1).unwrap(), &y);
    let equation = |offset| {
        c.sub_(
            &c.mul_(vec![shifted(offset), shifted(offset + 1), delta.clone()]),
            &c.one(),
        )
    };
    // The formal residual of C0 - 1/(n-20) cancels, but at n=20
    // the coefficients of both sequence terms vanish while the RHS is 1.
    assert_eq!(c.rsolve(&equation(-20), &y, &[]).unwrap(), None);
    // Moving the pole outside the nonnegative lattice preserves the solution.
    assert_eq!(
        c.rsolve(&equation(20), &y, &[]).unwrap(),
        Some(c.sub_(&c.symbol("C0"), &c.div_(&c.one(), &shifted(20))))
    );
}

#[test]
fn singular_refusals_and_invalid_operators() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    assert!(matches!(
        c.rsolve_poly(&[], &c.zero(), &n, 0),
        Err(Error::Index(_))
    ));
    assert!(matches!(
        c.rsolve_poly(&[c.zero(), c.zero()], &c.zero(), &n, 0),
        Err(Error::Type(_) | Error::RelationalTruth(_))
    ));
    let coeffs = [c.neg_(&c.add_(vec![n.clone(), c.int(4)])), n.clone()];
    // n*y(n + 1) = (n + 4)*y(n) has the solutions C*n*(n + 1)*(n + 2)*(n + 3).
    let (solution, constants) = c.rsolve_poly(&coeffs, &c.zero(), &n, 0).unwrap().unwrap();
    assert_eq!(constants.len(), 1);
    let at = |k: i64| c.subs_(&solution, &n, &c.int(k)).unwrap();
    for k in 1..6 {
        let residual = c.sub_(
            &c.mul_(vec![c.int(k), at(k + 1)]),
            &c.mul_(vec![c.int(k + 4), at(k)]),
        );
        assert!(c.expand(&residual).unwrap().is_zero());
    }
    assert!(!at(1).is_zero());
    assert_eq!(
        c.rsolve_poly(&[c.int(-1), c.one()], &c.div_(&c.one(), &n), &n, 0)
            .unwrap(),
        None
    );
}
