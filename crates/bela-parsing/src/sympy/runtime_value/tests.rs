use super::*;
#[test]
fn cpython_311_tokenizer_reports_eof_for_unbalanced_delimiters() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for source in ["(x+y", "x+y)"] {
        assert!(matches!(
            parse_runtime_value_for(&c, source, 11),
            Err(Fail::Core(crate::Error::Sympify(message)))
                if message.ends_with("TokenError: ('EOF in multi-line statement', (2, 0))")
        ));
    }
    assert!(matches!(
        parse_runtime_value_for(&c, "x+y)", 12),
        Err(Fail::Syntax(message)) if message == "unmatched ')'"
    ));
}

#[test]
fn nested_literal_types_and_expressions() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    assert!(
        matches!(parse_runtime_value(&c,"[x+1, (True, None), {'a': 2}]").unwrap(),RuntimeValue::List(v) if v.len()==3 && matches!(v[1],RuntimeValue::Tuple(_)) && matches!(v[2],RuntimeValue::Dict(_)))
    );
    assert!(
        matches!(parse_runtime_value(&c,"'x*(y+z)'").unwrap(),RuntimeValue::Str(s) if s=="x*(y+z)")
    );
    assert!(
        matches!(parse_runtime_value(&c,"{2*(x+y),3*(x+y)}").unwrap(),RuntimeValue::Set(v) if v.len()==2)
    );
    assert!(matches!(
        parse_runtime_value(&c, "(x+1)").unwrap(),
        RuntimeValue::Expr(_)
    ));
    assert!(matches!(parse_runtime_value(&c,"x,y").unwrap(),RuntimeValue::Tuple(v) if v.len()==2));
}
