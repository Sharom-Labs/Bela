use super::*;

fn atom(name: &str) -> Tok {
    Tok::S(name.into())
}
fn binary(head: &str, a: Tok, b: Tok) -> Tok {
    Tok::L(vec![atom(head), a, b])
}

#[test]
fn native_mixed_links_compound_precedence_and_rule_aliases() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let expected = binary("Set", atom("a"), binary("SetDelayed", atom("b"), atom("c")));
    assert_eq!(fullform("a=b:=c").unwrap(), expected);
    let parsed = parse_expr(&c, "a=b:=c").unwrap();
    let inner = c
        .apply(
            &FunctionHead::undefined("SetDelayed", &[]).unwrap(),
            &[c.symbol("b"), c.symbol("c")],
        )
        .unwrap();
    assert_eq!(
        parsed,
        c.apply(
            &FunctionHead::undefined("Set", &[]).unwrap(),
            &[c.symbol("a"), inner]
        )
        .unwrap()
    );
    assert_eq!(
        fullform("a+=b=c").unwrap(),
        binary("Set", binary("AddTo", atom("a"), atom("b")), atom("c"))
    );
    assert_eq!(
        fullform("a=b+=c").unwrap(),
        binary("Set", atom("a"), binary("AddTo", atom("b"), atom("c")))
    );
    let rules = binary(
        "Rule",
        atom("a"),
        binary("RuleDelayed", atom("b"), atom("c")),
    );
    assert_eq!(fullform(r"a\[Rule]b\[RuleDelayed]c").unwrap(), rules);
    assert_eq!(fullform("a->b:>c").unwrap(), rules);
    assert_eq!(
        fullform("a@@@b@@@c").unwrap(),
        fullform("a@@@(b@@@c)").unwrap()
    );
}
