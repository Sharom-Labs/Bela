use super::*;
#[test]
fn invoke_imports_caller_symbols_with_and_without_evaluate() {
    let source = bela_core::Context::with_options(bela_core::Options { flatten: true });
    let x = Value::Expr(source.symbol("x"));
    let c = Ctx::new(&source, &crate::NativeHost);
    let op = &super::super::class_identity7::INVOKE;
    for keywords in [
        vec![],
        vec![("evaluate", Value::Bool(false))],
        vec![("evaluate", Value::Bool(true))],
    ] {
        let a = crate::bind(op, vec![Value::Class("sin".into()), x.clone()], keywords).unwrap();
        assert_eq!(op.run(&c, &a).unwrap().py_repr().unwrap(), "sin(x)");
    }
}
