use super::*;
static ITERATE: Program = Program {
    native_body: None,
    runtime_owner: None,
    parameters: 1,
    locals: 2,
    body: &[
        Statement::Assign(0, Expr::List(&[])),
        Statement::For {
            local: 1,
            iterable: Expr::Call(
                &Expr::Global("builtins", "range", "range"),
                &[Expr::Argument(0)],
            ),
            body: &[Statement::ListAppend(Expr::Local(0), Expr::Local(1))],
        },
        Statement::Return(Expr::Call(
            &Expr::Global("builtins", "tuple", "tuple"),
            &[Expr::Local(0)],
        )),
    ],
};
#[test]
fn native_program_keeps_the_callers_callback_host() {
    struct Caller;
    impl crate::Host for Caller {
        fn call(&self, function: &Value, args: Vec<Value>) -> Result<Value> {
            assert!(matches!(function, Value::Str(name) if &**name == "caller"));
            assert!(args.is_empty());
            Ok(Value::Bool(true))
        }
    }
    static CALL: Program = Program {
        native_body: None,
        runtime_owner: None,
        parameters: 1,
        locals: 0,
        body: &[Statement::Return(Expr::Call(&Expr::Argument(0), &[]))],
    };
    let c = Ctx::new(bela_core::Context::global(), &Caller);
    assert!(matches!(
        CALL.run(&c, &[Value::str("caller")]).unwrap(),
        Value::Bool(true)
    ));
}

#[test]
fn conditional_return_checks_none_not_truth() {
    static CONDITIONAL: Program = Program {
        native_body: None,
        runtime_owner: None,
        parameters: 1,
        locals: 0,
        body: &[
            Statement::ReturnIfNotNone(Expr::Argument(0)),
            Statement::Return(Expr::Integer(97)),
        ],
    };
    let c = crate::protocols::native_ctx();
    for (value, expected) in [
        (Value::None, "97"),
        (Value::Bool(false), "False"),
        (Value::int(0), "0"),
        (Value::Tuple(vec![]), "()"),
    ] {
        let result = CONDITIONAL.run(&c, &[value]).unwrap();
        assert_eq!(super::super::repr::of(&c, &result).unwrap(), expected);
    }
}

#[test]
fn native_program_uses_native_containers_and_range() {
    let c = crate::protocols::native_ctx();
    for (stop, expected) in [(0, "()"), (-2, "()"), (3, "(0, 1, 2)")] {
        let result = ITERATE.run(&c, &[Value::int(stop)]).unwrap();
        assert_eq!(super::super::repr::of(&c, &result).unwrap(), expected);
    }
}
