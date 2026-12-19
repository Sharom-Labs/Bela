use super::*;
use crate::expr::Context;

#[test]
fn nonfinite_shape_validation_retains_formal_domain_route() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for atom in [c.oo(), c.neg_(&c.oo()), c.zoo(), c.nan()] {
        let m = Matrix::new(
            2,
            3,
            vec![atom, c.zero(), c.zero(), c.int(2), x.clone(), x.clone()],
        );
        assert_eq!(c.matrix_domain_name(&m, true).unwrap(), "EX");
        assert!(!c.matrix_eigenvects_uses_expr_domain(&m).unwrap());
    }
    let empty = Matrix::new(0, 3, vec![]);
    assert!(!c.matrix_eigenvects_uses_expr_domain(&empty).unwrap());
}

#[test]
fn nan_spectral_data_never_reaches_ex_nullspace_elimination() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for data in [
        vec![c.zero(), c.int(2), c.nan(), c.zero()],
        vec![c.nan(), c.zero(), c.zero(), c.one()],
    ] {
        let m = Matrix::new(2, 2, data);
        assert!(matches!(
            c.matrix_eigenvects_dom(&m),
            Err(MatrixError::Core(crate::Error::Polynomial(message)))
                if message == "Cannot construct CRootOf object for nan"
        ));
        assert!(matches!(
            c.matrix_eigenvects(&m),
            Err(MatrixError::Core(crate::Error::Polynomial(message)))
                if message == "Cannot construct CRootOf object for nan"
        ));
    }
}

#[test]
fn cubic_extension_basis_uses_domainmatrix_elimination() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let m = Matrix::new(
        3,
        3,
        [0, 0, -1, 1, 0, -1, 0, 1, 0]
            .into_iter()
            .map(|n| c.int(n))
            .collect(),
    );
    let parts = c.matrix_eigenvects_dom(&m).unwrap().unwrap();
    let [
        EigenPart::Algebraic {
            symbol,
            degree,
            multiplicity,
            basis,
            ..
        },
    ] = parts.as_slice()
    else {
        panic!("one irreducible cubic factor");
    };
    assert_eq!((*degree, *multiplicity), (3, 1));
    assert_eq!(
        *basis,
        vec![vec![
            c.add_(vec![c.pow_(symbol, &c.int(2)), c.one()]),
            symbol.clone(),
            c.one(),
        ]]
    );
}
