use super::*;
use crate::expr::Context;

#[test]
fn unsupported_real_count_is_not_a_completeness_certificate() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let (x, t, a, u, v) = (
        c.symbol("x"),
        c.symbol("t"),
        c.symbol("a"),
        c.symbol("u"),
        c.symbol("v"),
    );
    let h = c
        .poly_new(
            &c.add_(vec![x.clone(), t.clone()]),
            std::slice::from_ref(&x),
            None,
        )
        .unwrap();
    let q = c
        .poly_new(&c.sub_(&t, &a), std::slice::from_ref(&t), None)
        .unwrap();
    assert!(!c.get_real_roots(&q).unwrap().unwrap().certified);
    let components = [u.clone(), v.clone(), c.add_(vec![x.clone(), u]), v];
    let actual = c
        .log_to_real_complete(&h, &q, &x, &t, &components)
        .unwrap()
        .unwrap();
    let expected = c.mul_(vec![
        a.clone(),
        c.func_(Func::Log, vec![c.add_(vec![x, a])]),
    ]);
    assert_eq!(actual, expected);
}

#[test]
fn incomplete_symbolic_roots_require_rootsum_fallback() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let (x, t, a, u, v) = (
        c.symbol("x"),
        c.symbol("t"),
        c.symbol("a"),
        c.symbol("u"),
        c.symbol("v"),
    );
    let h = c
        .poly_new(
            &c.add_(vec![x.clone(), t.clone()]),
            std::slice::from_ref(&x),
            None,
        )
        .unwrap();
    let equation = c.add_(vec![c.pow_(&t, &c.int(5)), c.neg_(&t), a]);
    let q = c
        .poly_new(&equation, std::slice::from_ref(&t), None)
        .unwrap();
    let components = [u.clone(), v.clone(), c.add_(vec![x.clone(), u]), v];
    assert!(
        c.log_to_real_complete(&h, &q, &x, &t, &components)
            .unwrap()
            .is_none()
    );
}
