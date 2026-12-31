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

/// A scalar that can't be converted for want of work is an error at once, not
/// tried again in the same domain for ever.
#[test]
fn scaling_ends_once_the_work_is_used_up() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let a = c
        .pm_from_exprs(1, 1, &[c.one()], std::slice::from_ref(&y))
        .unwrap();
    let scalar = c.pow_(&c.add_(vec![x, y, c.one()]), &c.integer(3));
    let (scaled, used) = bela_par::work::limited(1, || {
        bela_par::work::charge(1);
        c.pm_scale(&a, &scalar)
    });
    assert!(scaled.is_err() && used.is_none());
    crate::build::take_deferred_error();
}
