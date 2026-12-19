use super::*;

#[test]
fn typed_literals_do_not_change_expression_only_compatibility() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    assert!(matches!(
        parse_value(&c, " ((True)) ").unwrap(),
        ParsedValue::Bool(true)
    ));
    assert!(matches!(
        parse_value(&c, "False").unwrap(),
        ParsedValue::Bool(false)
    ));
    assert!(matches!(
        parse_value(&c, "(None)").unwrap(),
        ParsedValue::None
    ));
    assert_eq!(parse_expr(&c, "True").unwrap(), c.boolean(true));
    assert!(matches!(parse_expr(&c, "None"), Err(Fail::Unsupported(_))));
    assert_eq!(parse_expr(&c, "α").unwrap(), c.symbol("α"));
    assert!(
        matches!(parse_value(&c, "true").unwrap(), ParsedValue::Expr(e) if e == c.boolean(true))
    );
    assert!(
        matches!(parse_value(&c, "false").unwrap(), ParsedValue::Expr(e) if e == c.boolean(false))
    );
}
