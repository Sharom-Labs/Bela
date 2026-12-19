use super::*;
use crate::expr::Context;
use crate::expr::Node;

#[test]
fn expression_sum_conversion_matches_clone_based_coefficient_order() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    for dom in [
        Dom::ZZ,
        Dom::QQ,
        Dom::QQ_I,
        Dom::RR(53),
        Ground::FF(7, true).dom(),
        c.ex_domain(),
    ] {
        let ring = PolyRing::with_order(
            vec![expr_gen(&x), expr_gen(&y)],
            dom.clone(),
            bela_polys::rings::MonomialOrder::Lex,
        );
        let mut args = vec![];
        for i in 0..60 {
            let n = (i % 11) - 5;
            let coeff = match &dom {
                Dom::QQ => c.rational(n, 7).unwrap(),
                Dom::QQ_I => c.add_(vec![
                    c.rational(n, 7).unwrap(),
                    c.mul_(vec![
                        c.imaginary_unit(),
                        c.rational((i % 3) - 1, 11).unwrap(),
                    ]),
                ]),
                Dom::RR(_) => c.float(n as f64 / 7.0),
                Dom::EX(_) => c.add_(vec![c.symbol("a"), c.int(n)]),
                _ => c.int(n),
            };
            args.push(c.mul_(vec![
                coeff,
                c.pow_(&x, &c.int(i % 5)),
                c.pow_(&y, &c.int((i / 5) % 5)),
            ]));
        }
        let sum = c.intern(Node::Add(args.into()));
        let mut original = SPoly::zero(&ring);
        for t in c.make_add_args(&sum) {
            original = original.add(&c.ring_from_expr(&t, &ring).unwrap());
        }
        let converted = c.ring_from_expr(&sum, &ring).unwrap();
        assert_eq!(converted, original, "domain={dom:?}");
        assert!(Arc::ptr_eq(&converted.ring, &ring));
        // The Python ring API uses the bridge entry point; verify it
        // against its own original accumulation/coercion route as well.
        let mut bridge_original = SPoly::zero(&ring);
        for t in c.make_add_args(&sum) {
            bridge_original =
                bridge_original.add(&crate::bridge::ring_from_expr(&t, &ring).unwrap());
        }
        assert_eq!(
            crate::bridge::ring_from_expr(&sum, &ring).unwrap(),
            bridge_original,
            "bridge domain={dom:?}"
        );
    }
}
