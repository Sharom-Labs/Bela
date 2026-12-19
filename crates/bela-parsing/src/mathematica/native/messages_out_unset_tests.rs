use super::*;

#[test]
fn output_references_unset_and_message_tags_survive_native_parsing() {
    crate::test_support::install_subsystems();
    let atom = |s: &str| Tok::S(s.into());
    assert_eq!(
        fullform("s::usage").unwrap(),
        Tok::L(vec![
            atom("MessageName"),
            atom("s"),
            Tok::L(vec![atom("_Str"), atom("usage")])
        ])
    );
    assert_eq!(
        fullform("%%").unwrap(),
        Tok::L(vec![atom("Out"), atom("-2")])
    );
    assert_eq!(
        fullform("x=.").unwrap(),
        Tok::L(vec![atom("Unset"), atom("x")])
    );
    assert_eq!(
        fullform("x=.5").unwrap(),
        Tok::L(vec![atom("Set"), atom("x"), atom(".5")])
    );
    let c = Context::new();
    assert_eq!(
        parse_expr(&c, "%%").unwrap(),
        c.apply(
            &FunctionHead::undefined("Out", &[]).unwrap(),
            &[c.integer(-2)]
        )
        .unwrap()
    );
    assert_eq!(
        parse_expr(&c, "x=.").unwrap(),
        c.apply(
            &FunctionHead::undefined("Unset", &[]).unwrap(),
            &[c.symbol("x")]
        )
        .unwrap()
    );
}
