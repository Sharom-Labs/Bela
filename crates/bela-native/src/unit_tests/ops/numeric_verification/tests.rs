use super::*;

#[test]
fn non_global_context() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let x = Value::Expr(core.symbol("x"));
    let z = symbols(&c, &x, &x, Value::None).expect("free symbols");
    let it = c.host.iterator(&z).expect("symbol iterator");
    let symbol = c.host.next_item(&it).unwrap().unwrap();
    let point = c
        .host
        .call_operation(
            &c,
            &super::super::core_random4::COMPLEX,
            vec![Value::int(2), Value::int(-1), Value::int(2), Value::int(-1)],
        )
        .expect("complex point");
    let replacements = Value::List(vec![Value::Tuple(vec![symbol, point])]);
    let value = method(&c, &x, "subs", vec![replacements]).expect("substitution");
    if let Value::Expr(e) = &value {
        core.add(vec![e.clone(), core.one()])
            .expect("substitution context");
    }
    let value = method(&c, &value, "n", vec![]).expect("evaluation");
    if let Value::Expr(e) = &value {
        core.add(vec![e.clone(), core.one()])
            .expect("evaluation context");
    }
    let result = c
        .host
        .call_operation(
            &c,
            &super::super::core_helpers4::H13,
            vec![value.clone(), value, Value::Float(1e-6)],
        )
        .expect("comparison");
    assert!(c.host.truthy(&result).unwrap());
    for args in [vec![x.clone(), x.clone()], vec![x.clone(), x.clone(), x]] {
        let result = c
            .host
            .call_operation(&c, &VERIFY_NUMERICALLY, args)
            .expect("verification");
        assert!(c.host.truthy(&result).unwrap());
    }
}
