use super::*;

fn atom(name: &str) -> Tok {
    Tok::S(name.into())
}
fn node(head: &str, args: Vec<Tok>) -> Tok {
    let mut values = vec![atom(head)];
    values.extend(args);
    Tok::L(values)
}

#[test]
fn formal_heads_and_completed_groups_stay_in_the_native_engine() {
    crate::test_support::install_subsystems();
    for (source, expected) in [
        ("a⋆b", node("Star", vec![atom("a"), atom("b")])),
        (
            "a⊕b⋆c",
            node(
                "CirclePlus",
                vec![atom("a"), node("Star", vec![atom("b"), atom("c")])],
            ),
        ),
        (
            "〈a,b〉?p",
            node(
                "PatternTest",
                vec![node("AngleBracket", vec![atom("a"), atom("b")]), atom("p")],
            ),
        ),
        (
            "(x+y)?p",
            node(
                "PatternTest",
                vec![node("Plus", vec![atom("x"), atom("y")]), atom("p")],
            ),
        ),
    ] {
        assert_eq!(fullform(source).unwrap(), expected, "{source}");
    }
    let c = Context::new();
    let expected = c
        .apply(
            &FunctionHead::undefined("Star", &[]).unwrap(),
            &[c.symbol("a"), c.symbol("b")],
        )
        .unwrap();
    assert_eq!(parse_expr(&c, "a⋆b").unwrap(), expected);
}
