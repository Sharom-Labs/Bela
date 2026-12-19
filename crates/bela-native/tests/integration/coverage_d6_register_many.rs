//! The decorator and its captures execute through NativeHost, without Python.
use bela_core::Context;
use bela_native::object::{attr, base, callable, iter, list};
use bela_native::op::{Op, Ty, pos, varargs, varkw};
use bela_native::{Args, Ctx, NativeHost, Result, Value};

static REGISTER: Op = Op::function(
    "test_register",
    "sympy_bela.test.register",
    &[
        pos("capture", Ty::Any),
        varargs("types", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |_c, a: &Args| {
        let log = list::of(&a.value(0)).expect("shared log");
        list::append(&log, Value::Tuple(a.varargs.clone()))?;
        list::append(
            &log,
            Value::Dict(
                a.varkw
                    .iter()
                    .map(|(k, v)| (Value::str(k), v.clone()))
                    .collect(),
            ),
        )?;
        Ok(function(&DECORATE, a.value(0)))
    },
);
static DECORATE: Op = Op::function(
    "test_decorate",
    "sympy_bela.test.decorate",
    &[pos("capture", Ty::Any), pos("func", Ty::Any)],
    Ty::Any,
    |_c, a: &Args| {
        list::append(&list::of(&a.value(0)).expect("shared log"), a.value(1))?;
        Ok(Value::int(999))
    },
);
fn function(op: &'static Op, capture: Value) -> Value {
    callable::function(callable::Function {
        op,
        captures: capture,
        capture_names: &["capture"],
        defaults: vec![],
        name: "test",
        qualname: "test",
        module: "sympy_bela.test",
    })
}
fn factory(c: &Ctx<'_>, target: Value, types: Vec<Value>) -> Result<Value> {
    let op = bela_native::find("Predicate.register_many").expect("registered operation");
    let args = std::iter::once(target).chain(types).collect();
    op.run(
        c,
        &bela_native::bind(op, args, vec![("option", Value::int(5))])?,
    )
}

#[test]
fn native_registration_expands_signatures_in_order_and_ignores_decorator_results() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let target = base::construct(
        &c,
        &Value::ClassIdentity(bela_native::ops::cnf_object::CNF.identity()),
        vec![],
        vec![],
    )?;
    let log = list::new(vec![]);
    attr::set(
        &c,
        &target,
        "register",
        function(&REGISTER, Value::Shared(log.object())),
    )?;
    let signature = list::new(vec![Value::int(2), Value::int(3)]);
    let decorator = factory(
        &c,
        target,
        vec![
            Value::int(1),
            Value::Shared(signature.object()),
            Value::Tuple(vec![]),
        ],
    )?;
    assert!(list::items(&log)?.is_empty());
    for _ in 0..2 {
        assert!(matches!(
            base::construct(&c, &decorator, vec![Value::int(37)], vec![])?,
            Value::None
        ));
    }
    let calls = list::items(&log)?;
    assert_eq!(calls.len(), 18);
    for (index, record) in calls.chunks(3).enumerate() {
        assert_eq!(iter::items(&c, &record[0])?.len(), [1, 2, 0][index % 3]);
        let Value::Dict(kwargs) = &record[1] else {
            panic!("keyword dictionary")
        };
        assert_eq!(kwargs.len(), 1);
        assert!(matches!(record[2], Value::Int(_)));
    }
    Ok(())
}

#[test]
fn native_nonsequence_signature_is_not_eagerly_inspected() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let decorator = factory(&c, Value::None, vec![Value::None])?;
    let error = base::construct(&c, &decorator, vec![Value::None], vec![]).unwrap_err();
    assert_eq!(
        bela_native::error::exception_class(&error),
        Some("AttributeError")
    );
    assert_eq!(
        bela_native::error::error_message(&error),
        "'NoneType' object has no attribute 'register'"
    );
    Ok(())
}
