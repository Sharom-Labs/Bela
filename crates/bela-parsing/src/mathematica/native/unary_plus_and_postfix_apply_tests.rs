use super::*;

#[test]
fn raw_unary_plus_and_postfix_call_order_have_native_value_certificates() {
    crate::test_support::install_subsystems();
    let atom = |x: &str| Tok::S(x.into());
    assert_eq!(
        fullform("+x").unwrap(),
        Tok::L(vec![atom("Plus"), atom("x")])
    );
    assert_eq!(
        fullform("a//b//c").unwrap(),
        Tok::L(vec![atom("c"), Tok::L(vec![atom("b"), atom("a")])])
    );
    let c = Context::new();
    assert_eq!(parse_expr(&c, "+x").unwrap(), c.symbol("x"));
    assert_eq!(parse_expr(&c, "8//Log2").unwrap(), c.integer(3));
    assert_eq!(parse_expr(&c, "Pi//Sin").unwrap(), c.zero());
}
