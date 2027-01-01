//! Kernel behaviour on `CRootOf`/`RootSum` nodes (comparison, the evalf
//! arithmetic memo). They were kernel unit tests; the nodes are built here,
//! so they run in this crate. The memo checks inspect evaluator-local state
//! through the evaluator's test probe (`bela_evalf::test_probe`).
#[allow(unused_imports)]
use crate::prelude::*;
use crate::rootof::PolyArg;
use bela_core::assume::is_number;
use bela_core::build::compare::is_comparable;
use bela_core::{Context, Func};

#[test]
fn algebraic_root_comparability_uses_exact_real_classification() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let poly = c.add_(vec![c.pow_(&x, &c.int(3)), x.clone(), c.int(3)]);
    for (index, expected) in [(0, true), (1, false), (2, false)] {
        let root = c
            .crootof_new(PolyArg::Expr(&poly), None, index, false)
            .unwrap();
        assert_eq!(is_comparable(&root), expected);
        assert_eq!(is_comparable(&root), expected);
    }
    let function = c.lambda1(&x, &c.func_(Func::Exp, vec![x.clone()])).unwrap();
    let sum = c
        .rootsum_new(&poly, Some(&function), None, true, false, false)
        .unwrap();
    for expression in [
        sum.clone(),
        c.add_(vec![sum.clone(), c.one()]),
        c.mul_(vec![sum.clone(), c.pi()]),
        c.pow_(&sum, &c.int(2)),
        c.func_(Func::Sin, vec![sum]),
    ] {
        assert!(!is_number(&expression));
        assert!(!is_comparable(&expression));
    }
}

#[test]
fn root_dependent_dags_keep_original_prefix_and_rounding_history() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let polynomial = c.sub_(&c.sub_(&c.pow_(&x, &c.int(3)), &x), &c.one());
    let root = c
        .crootof_new(PolyArg::Expr(&polynomial), Some(&x), 0, false)
        .unwrap();
    bela_evalf::test_probe::root_dependent_dags_keep_original_prefix_and_rounding_history(
        &c, &root,
    );
}

#[test]
fn complex_roots_of_every_degree_evaluate_as_bisection_does() {
    use super::evalf::{Interval, RootofEvalfContext};
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for degree in [3, 12, 34] {
        let poly = c.add_(vec![
            c.pow_(&x, &c.int(degree)),
            c.mul_(vec![c.int(-3), c.pow_(&x, &c.int(degree / 2))]),
            x.clone(),
            c.int(5),
        ]);
        // Ill-conditioned, as Wilkinson's polynomial.
        let close = (1..=degree / 2)
            .map(|k| c.add_(vec![c.pow_(&x, &c.int(2)), c.int(k)]))
            .collect();
        let close = c.add_(vec![c.expand(&c.mul_(close)).unwrap(), x.clone()]);
        let close = (degree < 20).then_some((&close, degree / 2 * 2 - 1));
        for (poly, index) in close.into_iter().chain([(&poly, degree - 1)]) {
            let root = c
                .crootof_new(PolyArg::Expr(poly), None, index, false)
                .unwrap();
            let digits = crate::build::evalf::prec_to_dps(30);
            let corners = || match c.crootof_interval(&root).unwrap() {
                Interval::Complex(z) => z.as_tuple(),
                Interval::Real(_) => panic!("a real root"),
            };
            let start = corners();
            let fast = c.crootof_evalf(&root, 30).unwrap();
            let near = corners();
            c.crootof_reset(&root).unwrap();
            assert_eq!(corners(), start);
            let slow = c.crootof_eval_rational(&root, None, None, digits).unwrap();
            assert!(corners() == near && near != start, "{degree} {index}");
            assert_eq!(c.eval_evalf_at(&slow, 30).unwrap(), fast);
        }
    }
}
