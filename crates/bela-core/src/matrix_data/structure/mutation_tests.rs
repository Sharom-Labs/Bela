use super::*;
#[test]
fn checked_swaps_are_in_place_and_failed_bounds_leave_storage_unchanged() {
    let c = Context::new();
    let mut matrix = Matrix::new(2, 3, (1..=6).map(|n| c.int(n)).collect());
    matrix.swap_rows_checked(0, 1).unwrap();
    matrix.swap_cols_checked(0, 2).unwrap();
    assert_eq!(matrix.data, [6, 5, 4, 3, 2, 1].map(|n| c.int(n)));
    let original = matrix.data.clone();
    assert!(matrix.swap_rows_checked(0, 2).is_err());
    assert!(matrix.swap_cols_checked(3, 0).is_err());
    assert_eq!(matrix.data, original);
}
#[test]
fn fill_canonicalizes_false_and_numeric_zero() {
    let c = Context::new();
    let mut matrix = Matrix::new(1, 2, vec![c.int(1), c.int(2)]);
    matrix.fill(c.boolean(false));
    assert_eq!(matrix.data, vec![c.zero(), c.zero()]);
    matrix.fill(c.symbol("x"));
    assert_eq!(matrix.data, vec![c.symbol("x"), c.symbol("x")]);
}
