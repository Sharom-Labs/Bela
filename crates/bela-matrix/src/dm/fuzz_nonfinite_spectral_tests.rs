use super::*;
use crate::EigenPart;
use crate::eigen::EigenContext;
use crate::expr::Context;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

#[test]
fn charpoly_preserves_coefficient_slots_before_specialization() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::new(2, 2, vec![c.zero(), c.zero(), c.one(), c.neg_(&c.oo())]);
    let p = c.matrix_charpoly_poly(&m, &c.symbol("lambda")).unwrap();
    assert!(p.dom.is_ex());
    assert_eq!(
        c.poly_all_coeffs(&p).unwrap(),
        vec![c.one(), c.oo(), c.zero()]
    );
}

#[test]
fn finite_spectral_specializations_have_independent_residuals() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let lambda = c.symbol("lambda");
    for value in [-7, -2, 2, 3, 11] {
        let m = Matrix::new(
            3,
            3,
            vec![
                c.zero(),
                c.int(-1),
                c.int(2),
                c.zero(),
                c.zero(),
                c.one(),
                c.one(),
                c.int(value),
                c.zero(),
            ],
        );
        let p = c.matrix_charpoly_poly(&m, &lambda).unwrap();
        assert_eq!(
            c.poly_all_coeffs(&p).unwrap(),
            vec![c.one(), c.zero(), c.int(-value - 2), c.one()]
        );
        let triangular = Matrix::new(2, 2, vec![c.zero(), c.int(-value), c.zero(), c.int(2)]);
        let parts = c.matrix_eigenvects_dom(&triangular).unwrap().unwrap();
        for part in parts {
            let EigenPart::Rational { value, basis, .. } = part else {
                panic!("rational finite specialization");
            };
            for vector in basis {
                let v = Matrix::new(2, 1, vector);
                assert_eq!(
                    c.matrix_mul(&triangular, &v),
                    c.matrix_scalar_mul(&v, &value, false)
                );
            }
        }
    }
}

#[test]
fn formal_eigenbasis_preserves_literal_unit_and_zero_entries() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::new(2, 2, vec![c.zero(), c.neg_(&c.oo()), c.zero(), c.int(2)]);
    let parts = c.matrix_eigenvects_dom(&m).unwrap().unwrap();
    assert_eq!(parts.len(), 2);
    for part in parts {
        let EigenPart::Rational {
            value,
            multiplicity,
            basis,
        } = part
        else {
            panic!("two rational eigenvalues");
        };
        assert_eq!(multiplicity, 1);
        if value.is_zero() {
            assert_eq!(basis, vec![vec![c.one(), c.zero()]]);
        } else {
            assert_eq!(value, c.int(2));
            assert_eq!(basis, vec![vec![c.neg_(&c.oo()), c.one()]]);
        }
    }
}
