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

/// Once the work is used up, a division in the domain fails and the scalar
/// can't be converted. It must not be tried again in the same domain for ever.
#[test]
fn scaling_ends_once_the_work_is_used_up() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let scalar = c.div_(&x, &c.add_(vec![x.clone(), c.one()]));
    let (field, _) = c.construct_domain(std::slice::from_ref(&scalar)).unwrap();
    let a = c
        .pm_from_exprs(1, 1, &[c.one()], std::slice::from_ref(&y))
        .unwrap();
    let a = c.pm_to_ring(&a, &[y], &field).unwrap();
    assert!(c.pm_scale(&a, &scalar).is_ok());
    let mut scaled = None;
    let found = bela_par::work::limited(1, || {
        bela_par::work::charge(1);
        scaled = Some(c.pm_scale(&a, &scalar));
    });
    assert!(found.is_none() && scaled.is_some_and(|scaled| scaled.is_err()));
}
