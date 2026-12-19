use bela_core::{Context, EqualsValue};
use bela_parsing::sympy::parse_expr;

#[test]
fn unknown_nonconstant_difference_is_not_a_failure_expression() {
    bela_engine::install_all();
    let c = Context::new();
    let f = parse_expr(&c, "f(x)").unwrap();
    let g = parse_expr(&c, "g(x)").unwrap();
    for failing in [false, true] {
        assert!(matches!(
            c.equals_full(&f, &g, failing).unwrap(),
            EqualsValue::Unknown
        ));
    }
    assert!(matches!(
        c.equals_full(&f, &f, true).unwrap(),
        EqualsValue::True
    ));
    assert!(matches!(
        c.equals_full(&f, &c.zero(), true).unwrap(),
        EqualsValue::False
    ));
}
