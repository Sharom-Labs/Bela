use super::*;
use crate::expr::Context;
#[test]
fn public_scalar_transforms_preserve_float_zero_and_reject_boolean_cells() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let zero = c.float(0.0);
    let m = Matrix::new(1, 1, vec![zero.clone()]);
    assert_eq!(c.matrix_conjugate_checked(&m).unwrap().data, vec![zero]);
    let m = Matrix::new(1, 1, vec![c.boolean(true)]);
    assert!(matches!(
        c.matrix_conjugate_checked(&m),
        Err(crate::Error::Attribute(_))
    ));
    assert!(matches!(
        c.matrix_adjoint_checked(&m),
        Err(crate::Error::Attribute(_))
    ));
}
