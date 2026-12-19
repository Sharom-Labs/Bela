//! Prep regression cases: run only in the integration suite.
use bela_core::OrthoKind;
use bela_core::build::inequality_types::RatItem;
use bela_core::{Context, Expr, Func};
#[allow(unused_imports)]
use bela_sets::prelude::*;

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

#[test]
fn polynomial_services_keep_coefficient_order_and_normalization() {
    let c = context();
    let x = c.symbol("x");
    let p = bela_core::ext::polys::polys();
    let f = c.add_(vec![c.pow_(&x, &c.int(2)), c.one()]);
    assert_eq!(
        p.all_coeffs(&c, &f, &[x.clone()]).unwrap(),
        vec![c.one(), c.zero(), c.one()]
    );
    assert_eq!(p.polynomial_expr(&c, &f, &[x.clone()]).unwrap(), f);
    let (scale, n, d) = p.polynomial_cancel(&c, &f, &f, &[x.clone()]).unwrap();
    assert_eq!(c.div_(&c.mul_(vec![scale, n]), &d), c.one());
    let sine = c.func_(Func::Sin, vec![x.clone()]);
    assert!(p.efficient_coeffs(&c, &sine, &x).unwrap().is_none());
    assert_eq!(p.gcd_list(&c, &[c.int(6), c.int(10)]).unwrap(), c.int(2));
    assert!(p.rational_polynomial(&c, &f, &[x.clone()]));
    assert!(!p.rational_polynomial(&c, &sine, &[x]));
}

#[test]
fn kernel_orthogonal_functions_use_polytools_without_typed_polys() {
    let c = context();
    let x = c.symbol("x");
    let p = bela_core::ext::polys::polys();
    let got = p
        .named_poly_expr(&c, OrthoKind::Legendre, &c.int(2), Some(&x), &[])
        .unwrap();
    let expected = c.div_(
        &c.sub_(&c.mul_(vec![c.int(3), c.pow_(&x, &c.int(2))]), &c.one()),
        &c.int(2),
    );
    assert_eq!(c.expand_(&got), c.expand_(&expected));
    assert_eq!(
        p.named_poly_derivative(&c, OrthoKind::Legendre, &c.int(2), &x, &[], 1)
            .unwrap(),
        c.mul_(vec![c.int(3), x])
    );
}

#[test]
fn moved_inequality_engine_preserves_closed_roots_and_open_infinities() {
    let c = context();
    let x = c.symbol("x");
    let f = c.sub_(&c.pow_(&x, &c.int(2)), &c.one());
    let got = c
        .reduce_rational_inequalities(&[vec![RatItem::Pair(f, ">=".into())]], &x, false)
        .unwrap();
    let left = c.interval(&c.neg_oo(), &c.int(-1), true, false).unwrap();
    let right = c.interval(&c.one(), &c.oo(), false, true).unwrap();
    assert_eq!(got, c.union2(&left, &right).unwrap());
}

#[test]
fn moved_radical_and_gosper_algorithms_are_reached_from_kernel_entries() {
    let c = context();
    let x = c.symbol("x");
    let factorial = c.func_(Func::Factorial, vec![x.clone()]);
    assert_eq!(
        c.hypersimp(&factorial, &x).unwrap(),
        Some(c.add_(vec![x, c.one()]))
    );
    let sqrt = |e: &Expr| c.pow_(e, &c.half());
    let nested = sqrt(&c.add_(vec![c.int(5), c.mul_(vec![c.int(2), sqrt(&c.int(6))])]));
    assert_eq!(
        c.sqrtdenest(&nested, 3).unwrap(),
        c.add_(vec![sqrt(&c.int(2)), sqrt(&c.int(3))])
    );
}
