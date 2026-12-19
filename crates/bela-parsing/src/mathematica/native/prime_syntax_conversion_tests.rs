use super::*;

#[test]
fn raw_curried_compounds_do_not_change_legacy_held_values() {
    crate::test_support::install_subsystems();
    let atom = |s: &str| Tok::S(s.into());
    assert_eq!(
        fullform("f[x]''").unwrap(),
        Tok::L(vec![
            Tok::L(vec![atom("Derivative"), atom("2")]),
            Tok::L(vec![atom("f"), atom("x")])
        ])
    );
    assert_eq!(
        fullform("a@b'").unwrap(),
        Tok::L(vec![
            Tok::L(vec![atom("Derivative"), atom("1")]),
            Tok::L(vec![atom("a"), atom("b")])
        ])
    );
    let c = Context::new();
    let f = FunctionHead::undefined("f", &[]).unwrap();
    let d = FunctionHead::undefined("Derivative", &[]).unwrap();
    let fx = c.apply(&f, &[c.symbol("x")]).unwrap();
    let expected = c.apply(&d, &[c.apply(&d, &[fx]).unwrap()]).unwrap();
    assert_eq!(parse_expr(&c, "f[x]''").unwrap(), expected);
    assert_eq!(parse_expr(&c, "Sin'@0").unwrap(), c.one());
}
