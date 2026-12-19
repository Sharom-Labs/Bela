use super::*;

#[test]
fn prefix_calls_and_flat_spans_preserve_order_and_arguments_natively() {
    crate::test_support::install_subsystems();
    let atom = |s: &str| Tok::S(s.into());
    assert_eq!(
        fullform("a@b@c").unwrap(),
        Tok::L(vec![atom("a"), Tok::L(vec![atom("b"), atom("c")])])
    );
    assert_eq!(
        fullform("a;;b;;c").unwrap(),
        Tok::L(vec![atom("Span"), atom("a"), atom("b"), atom("c")])
    );
    let c = Context::new();
    assert_eq!(parse_expr(&c, "Log2@Sqrt@256").unwrap(), c.integer(4));
    assert_eq!(parse_expr(&c, "Sin@Pi").unwrap(), c.zero());
    let expected = c
        .apply(
            &FunctionHead::undefined("Span", &[]).unwrap(),
            &[c.symbol("a"), c.symbol("b"), c.symbol("c")],
        )
        .unwrap();
    assert_eq!(parse_expr(&c, "a;;b;;c").unwrap(), expected);
}
