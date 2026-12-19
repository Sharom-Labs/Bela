use super::*;

#[test]
fn blank_ownership_and_slot_adjacency_are_engine_rules() {
    crate::test_support::install_subsystems();
    let atom = |s: &str| Tok::S(s.into());
    assert_eq!(
        fullform("f[b]_c").unwrap(),
        Tok::L(vec![
            atom("Times"),
            Tok::L(vec![atom("f"), atom("b")]),
            Tok::L(vec![atom("Blank"), atom("c")])
        ])
    );
    assert_eq!(
        fullform("#name").unwrap(),
        Tok::L(vec![atom("Slot"), Tok::L(vec![atom("_Str"), atom("name")])])
    );
    assert_eq!(
        fullform("# name").unwrap(),
        Tok::L(vec![
            atom("Times"),
            Tok::L(vec![atom("Slot"), atom("1")]),
            atom("name")
        ])
    );
    assert_eq!(fullform("_").unwrap(), Tok::L(vec![atom("Blank")]));
    let c = Context::new();
    let blank = c
        .apply(&FunctionHead::undefined("Blank", &[]).unwrap(), &[])
        .unwrap();
    assert_eq!(parse_expr(&c, "_").unwrap(), blank);
}
