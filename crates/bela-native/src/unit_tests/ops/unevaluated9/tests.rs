use super::*;
#[test]
fn native_star_call_uses_evaluate_and_precise_errors() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let func = Value::Function(bela_core::raw::FunctionRef::Builtin(bela_core::Func::Sin));
    let cls = Value::ClassIdentity(UNEVALUATED.identity());
    let object = base::construct(
        &c,
        &cls,
        vec![func.clone(), Value::Tuple(vec![Value::int(0)])],
        vec![],
    )
    .unwrap();
    let value = attr::call(&c, &object, "as_unevaluated_basic", vec![]).unwrap();
    assert_eq!(value.py_repr().unwrap(), "sin(0)");
    for (args, name) in [
        (Value::None, "NoneType"),
        (Value::int(1), "int"),
        (Value::Bool(false), "bool"),
    ] {
        attr::set(&c, &object, "args", args).unwrap();
        let error = attr::call(&c, &object, "as_unevaluated_basic", vec![]).unwrap_err();
        assert!(
            matches!(error, crate::NativeError::Core(bela_core::Error::Type(ref message)) if message == &format!("sympy.functions.elementary.trigonometric.sin() argument after * must be an iterable, not {name}"))
        );
    }
}
