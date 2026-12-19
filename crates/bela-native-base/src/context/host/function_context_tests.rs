use super::*;

#[test]
fn function_calls_import_symbols_retained_from_another_context() {
    let source = Context::with_options(bela_core::Options { flatten: true });
    let function = Value::Function(bela_core::raw::FunctionRef::Builtin(bela_core::Func::Sin));
    let x = Value::Expr(source.symbol("x"));
    for keywords in [
        vec![],
        vec![("evaluate".into(), Value::Bool(false))],
        vec![("evaluate".into(), Value::Bool(true))],
    ] {
        assert_eq!(
            NativeHost
                .call_kw(&function, vec![x.clone()], keywords)
                .unwrap()
                .py_repr()
                .unwrap(),
            "sin(x)"
        );
    }
}
