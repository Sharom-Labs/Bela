use super::*;
use crate::expr::Context;

#[test]
fn scalar_extension_unifies_full_polynomial_matrix_ring() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let ground = Dom::Frac(PolyRing::new(vec![expr_gen(&x)], Dom::QQ));
    let a = c
        .pm_from_exprs(1, 1, &[c.one()], std::slice::from_ref(&y))
        .unwrap();
    let a = c.pm_to_ring(&a, &[y], &ground).unwrap();
    assert!(c.pm_scale(&a, &x).is_ok());
    assert!(matches!(
        c.pm_scale(&a, &c.div_(&x, &z)),
        Err(Error::Polynomial(ref m))
            if m == "GeneratorsError: polynomial ring and it's ground domain share generators"
    ));
}
