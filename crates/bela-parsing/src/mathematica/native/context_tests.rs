use super::*;

#[test]
fn system_and_context_names_remain_distinct_native_symbols() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for name in ["$Version", "x$1", "Other`sym", "$", "a``b"] {
        assert_eq!(parse_expr(&c, name).unwrap(), c.symbol(name));
        assert_eq!(
            super::super::tokenize(name).unwrap(),
            vec![Tok::S(name.into())]
        );
    }
    let expected = &c.symbol("$x") + &c.symbol("x");
    assert_eq!(parse_expr(&c, "$x + x").unwrap(), expected);
    for context in ["Global", "System"] {
        assert_eq!(
            parse_expr(&c, &format!("{context}`x")).unwrap(),
            c.symbol("x")
        );
        assert_eq!(
            parse_expr(&c, &format!("{context}`x - x")).unwrap(),
            c.integer(0)
        );
    }
    assert_eq!(parse_expr(&c, "System`Pi").unwrap(), c.special(Special::Pi));
    assert_eq!(
        parse_expr(&c, "α + β").unwrap(),
        &c.symbol("α") + &c.symbol("β")
    );
    assert_eq!(parse_expr(&c, "$α").unwrap(), c.symbol("$α"));
    assert_eq!(parse_expr(&c, "Log[ExponentialE^2]").unwrap(), c.integer(2));
    assert_eq!(
        parse_expr(&c, "ImaginaryI^2 + ImaginaryJ^2").unwrap(),
        c.integer(-2)
    );
    assert_eq!(parse_expr(&c, r"x\[Beta]y").unwrap(), c.symbol("xβy"));
    assert_eq!(
        parse_expr(&c, r"Sin[\[Alpha]]").unwrap(),
        parse_expr(&c, "Sin[α]").unwrap()
    );
    let name = "\u{10940}";
    let full = super::super::fullform_version(&format!("{name}[x]"), IdentifierVersion::Unicode17)
        .unwrap();
    let function = FunctionHead::undefined(name, &[]).unwrap();
    assert_eq!(
        to_expr_version(&c, &full, IdentifierVersion::Unicode17).unwrap(),
        c.apply(&function, &[c.symbol("x")]).unwrap()
    );
    let literal = Tok::S(format!("${name}"));
    assert!(to_expr_version(&c, &literal, IdentifierVersion::Unicode16).is_err());
    assert_eq!(
        to_expr_version(&c, &literal, IdentifierVersion::Unicode17).unwrap(),
        c.symbol(&format!("${name}"))
    );
}
