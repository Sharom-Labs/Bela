use super::*;

#[test]
fn expression_conversion_and_function_calls_use_the_evaluation_context() {
    let foreign = {
        let source = Context::new();
        Value::Expr(source.symbol("x"))
    };
    let core = Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    for expression in [
        c.convert(&foreign).unwrap(),
        c.sympify_expr(&foreign).unwrap(),
    ] {
        assert!(core.add([expression, core.one()]).is_ok());
    }
    for function in [
        Value::Class("sin".into()),
        Value::Function(bela_core::raw::FunctionRef::Builtin(bela_core::Func::Sin)),
    ] {
        let value = c.call_value(&function, vec![foreign.clone()]).unwrap();
        let Value::Expr(expression) = value else {
            panic!("expected an expression")
        };
        assert_eq!(expression.to_string(), "sin(x)");
        assert!(core.add([expression, core.one()]).is_ok());
    }
}
