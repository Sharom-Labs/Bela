use super::*;
use crate::expr::Context;

#[test]
fn lu_callback_unknown_prefers_known_nonzero() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let m = Matrix::new(2, 2, vec![x.clone(), c.one(), c.one(), c.zero()]);
    let mut seen = vec![];
    let (lu, swaps) = c
        .lu_decomposition_with_zero::<MatrixError>(&m, true, &mut |e, truth| {
            seen.push((e.clone(), truth));
            Ok(if *e == x { None } else { c.is_zero_fact(e) })
        })
        .unwrap();
    assert_eq!(swaps, vec![(0, 1)]);
    assert_eq!(lu.data, vec![c.one(), c.zero(), x.clone(), c.one()]);
    assert_eq!(seen, vec![(x, false), (c.one(), false), (c.one(), true)]);
}

#[test]
fn lu_callback_multiple_rhs_and_consistency() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::new(
        3,
        2,
        vec![c.one(), c.zero(), c.zero(), c.one(), c.one(), c.one()],
    );
    let b = Matrix::new(
        3,
        2,
        vec![c.one(), c.int(2), c.int(3), c.int(4), c.int(4), c.int(6)],
    );
    let sol = c
        .matrix_lu_solve_with_zero::<MatrixError>(&m, &b, &mut |e, _| Ok(c.is_zero_fact(e)), |e| e)
        .unwrap();
    assert_eq!(sol.data, vec![c.one(), c.int(2), c.int(3), c.int(4)]);
    let mut bad = b;
    bad.setitem(&c, 2, 0, c.int(9));
    assert!(matches!(
        c.matrix_lu_solve_with_zero::<MatrixError>(
            &m,
            &bad,
            &mut |e, _| Ok(c.is_zero_fact(e)),
            |e| e
        ),
        Err(MatrixError::Value(_))
    ));
}

#[test]
fn lu_callback_failure_short_circuits() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::eye(&c, 2);
    let mut calls = 0;
    let result = c.lu_decomposition_with_zero::<MatrixError>(&m, false, &mut |_, _| {
        calls += 1;
        Err(MatrixError::Type("callback marker".into()))
    });
    assert!(matches!(result, Err(MatrixError::Type(ref s)) if s == "callback marker"));
    assert_eq!(calls, 1);
    assert_eq!(m.data, Matrix::eye(&c, 2).data);
}
