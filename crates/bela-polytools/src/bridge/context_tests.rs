use super::*;
use bela_polys::rings::big::BigPoly;

#[test]
fn sparse_expression_conversion_uses_the_generator_context() {
    crate::test_support::install_subsystems();
    // Warm global state first, then exercise two independent sessions.
    for c in [Context::global().clone(), Context::new(), Context::new()] {
        let x = c.symbol("bridge_context_x");
        let gens = vec![x.clone()];
        let ring = PolyRing::new(gens.iter().map(expr_gen).collect(), Dom::QQ);
        let quadratic = SPoly::from_terms(
            &ring,
            [
                (vec![2], Coef::Rat(BigRational::from_integer(2.into()))),
                (vec![1], Coef::Rat(BigRational::from_integer(3.into()))),
                (vec![0], Coef::Rat(BigRational::from_integer(5.into()))),
            ],
        );
        let expected = c.add_(vec![
            c.mul_(vec![c.int(2), c.pow_(&x, &c.int(2))]),
            c.mul_(vec![c.int(3), x]),
            c.int(5),
        ]);
        for (p, expected) in [
            (quadratic, expected),
            (SPoly::zero(&ring), c.zero()),
            (SPoly::one(&ring), c.one()),
        ] {
            for actual in [
                poly_as_expr(&p, &gens),
                big_poly_as_expr(&BigPoly::from_small(&p), &gens),
            ] {
                assert_eq!(actual, expected);
                assert!(c.owns(&actual));
                assert!(
                    crate::traverse::post_order(&[actual])
                        .iter()
                        .all(|e| c.owns(e))
                );
                assert!(crate::build::take_pending_error().is_none());
            }
        }
    }
}
