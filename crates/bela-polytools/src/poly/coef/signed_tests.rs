use super::*;

#[test]
fn laurent_coefficients_roundtrip_through_native_storage() {
    crate::test_support::install_subsystems();
    let ctx = Context::global();
    let x = ctx.symbol("laurent_x");
    let ring = PolyRing::new(vec![expr_gen(&x)], Dom::QQ);
    let value = polynomial_from_terms(
        &ring,
        [
            (vec![Integer::from(-2)], ring.dom.one()),
            (vec![Integer::from(1)], ring.dom.from_int(2)),
        ],
    )
    .unwrap();
    let Coef::BigPoly(p) = &value else {
        panic!("signed native storage")
    };
    assert!(p.to_machine().is_none());
    let expected = ctx.add_(vec![
        ctx.pow_(&x, &ctx.int(-2)),
        ctx.mul_(vec![ctx.int(2), x.clone()]),
    ]);
    assert_eq!(coef_to_expr(ctx, &value), expected);
    assert_eq!(
        crate::bridge::big_poly_as_expr(p, std::slice::from_ref(&x)),
        expected
    );
    let square = Coef::Poly(std::sync::Arc::new(SPoly::generator(&ring, 0).pow(2)));
    let product = Dom::Poly(ring).mul(&value, &square);
    assert!(matches!(product, Coef::Poly(_)));
    assert_eq!(
        coef_to_expr(ctx, &product),
        ctx.add_(vec![
            ctx.one(),
            ctx.mul_(vec![ctx.int(2), ctx.pow_(&x, &ctx.int(3))])
        ])
    );
}
#[test]
fn dense_old_ring_data_uses_the_receiving_generators() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let x = c.symbol("old_target_x");
    let y = c.symbol("old_source_y");
    let source = PolyRing::new(vec![expr_gen(&y)], Dom::QQ);
    let target = PolyRing::new(vec![expr_gen(&x)], Dom::QQ);
    let value = Coef::Poly(std::sync::Arc::new(SPoly::generator(&source, 0)));
    let old = bela_polys::agca::old_poly_ring(
        Dom::QQ,
        vec![expr_gen(&x)],
        bela_polys::agca::Order::Mono(bela_polys::orderings::MonomialOrder::Grevlex),
    )
    .unwrap();
    assert_eq!(dom_coef_to_expr(c, &value, &old), x);
    assert_eq!(dom_coef_to_expr(c, &value, &Dom::Poly(target)), y);
}
