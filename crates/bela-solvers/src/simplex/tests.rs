use super::*;
use crate::expr::Context;

#[test]
fn degenerate_zero_rhs_proves_infeasibility() {
    let c = Context::new();
    let a: Mat = [[0, -1], [1, 1], [-1, -1], [1, 2]]
        .into_iter()
        .map(|r| r.into_iter().map(|n| c.int(n)).collect())
        .collect();
    let b = [0, 1, -1, 0].map(|n| c.int(n));
    let error = c
        .simplex(&a, &b, &[c.zero(), c.zero()], &c.int(5), false)
        .unwrap_err();
    assert!(error.to_string().contains("InfeasibleLPError"));
}

#[test]
fn nonbasic_values_are_native_zeros() {
    let c = Context::new();
    let (_, primal, dual) = c
        .simplex(
            &vec![vec![c.int(-1), c.zero()], vec![c.zero(), c.int(-1)]],
            &[c.zero(), c.zero()],
            &[c.zero(), c.zero()],
            &c.zero(),
            false,
        )
        .unwrap();
    assert!(primal.iter().chain(&dual).all(|e| e == &c.zero()));
}
