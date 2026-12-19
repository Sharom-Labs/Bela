use super::*;
use crate::expr::Context;
use crate::expr::Special;

#[test]
fn formal_inverse_specialization_preserves_zero_slots() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let involution = Matrix::new(2, 2, vec![c.int(-1), c.neg_(&c.oo()), c.zero(), c.one()]);
    assert_eq!(c.matrix_inv(&involution).unwrap(), involution);
    let upper = Matrix::new(2, 2, vec![c.one(), c.one(), c.zero(), c.oo()]);
    assert_eq!(
        c.matrix_inv(&upper).unwrap(),
        Matrix::new(2, 2, vec![c.one(), c.zero(), c.zero(), c.zero()])
    );
    let nan = c.special(Special::NaN);
    let lower = Matrix::new(2, 2, vec![c.one(), c.zero(), nan.clone(), c.int(2)]);
    assert_eq!(
        c.matrix_inv(&lower).unwrap(),
        Matrix::new(
            2,
            2,
            vec![c.one(), c.zero(), nan, c.div_(&c.one(), &c.int(2))]
        )
    );
}

#[test]
fn finite_entry_specializations_certify_both_inverse_products() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for value in [-7, -2, 2, 3, 11] {
        let m = Matrix::new(2, 2, vec![c.one(), c.int(2), c.int(value), c.int(-1)]);
        let inverse = c.matrix_inv(&m).unwrap();
        assert_eq!(c.matrix_mul(&m, &inverse), Matrix::eye(&c, 2));
        assert_eq!(c.matrix_mul(&inverse, &m), Matrix::eye(&c, 2));
    }
}
