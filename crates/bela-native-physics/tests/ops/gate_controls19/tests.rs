use super::*;

#[test]
fn standalone_arbitrary_owner_and_live_control_value() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    // A general mutable dictionary-layout owner, deliberately not a gate.
    let spec = &super::super::hyper_operator10::CLASS;
    let owner =
        base::construct(&c, &Value::ClassIdentity(spec.identity()), vec![], vec![]).unwrap();
    attr::set(&c, &owner, "controls", Value::Tuple(vec![Value::int(0)])).unwrap();
    attr::set(&c, &owner, "control_value", Value::int(0)).unwrap();
    let call = |qubit| {
        let args = crate::bind::<String>(&CGATE_EVAL_CONTROLS, vec![owner.clone(), qubit], vec![])
            .unwrap();
        CGATE_EVAL_CONTROLS.run(&c, &args).unwrap()
    };
    assert!(matches!(
        call(Value::List(vec![Value::int(0)])),
        Value::Bool(true)
    ));
    attr::set(&c, &owner, "control_value", Value::int(1)).unwrap();
    assert!(matches!(
        call(Value::List(vec![Value::int(0)])),
        Value::Bool(false)
    ));
    attr::set(&c, &owner, "controls", Value::Tuple(vec![])).unwrap();
    assert!(matches!(call(Value::None), Value::Bool(true)));
}
