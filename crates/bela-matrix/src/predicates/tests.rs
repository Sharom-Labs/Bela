use super::*;
use crate::expr::Context;
#[test]
fn diagonal_unknown_is_not_false_and_definite_nonzero_dominates_unknown() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::new(2, 2, vec![c.zero(), c.symbol("x"), c.zero(), c.zero()]);
    assert_eq!(c.matrix_structure(&m, Structure::Diagonal), None);
    assert_eq!(c.matrix_structure(&m, Structure::ZeroMatrix), None);
    let m = Matrix::new(2, 2, vec![c.zero(), c.symbol("x"), c.one(), c.zero()]);
    assert_eq!(c.matrix_structure(&m, Structure::Diagonal), Some(false));
}
