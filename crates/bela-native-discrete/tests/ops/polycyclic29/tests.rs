use super::*;

fn run(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Result<Value> {
    op.run(
        c,
        &crate::bind::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}

#[test]
fn canonical_constructor_owns_live_group_and_presentation() {
    let c = crate::protocols::native_ctx();
    let permutation = super::super::combinatorics::support::perm(&c, &[1, 2, 0]).unwrap();
    let pcgs = Value::Shared(crate::object::list::new(vec![permutation.clone()]).object());
    let orders = Value::Shared(crate::object::list::new(vec![Value::int(3)]).object());
    let group = |generators| {
        Value::Expr(
            super::super::combinatorics::group_state::group_expr(
                c.core,
                bela_combinatorics::group::series::group(generators),
            )
            .unwrap(),
        )
    };
    let series = Value::List(vec![group(vec![vec![1, 2, 0]]), group(vec![vec![0, 1, 2]])]);
    let pc = construct(
        &c,
        &POLYCYCLIC_CLASS,
        vec![pcgs.clone(), series, orders.clone()],
    )
    .unwrap();
    assert!(crate::object::instance::of(&pc).is_some());
    let collector = attr::get(&c, &pc, "collector").unwrap();
    assert!(crate::object::instance::of(&collector).is_some());
    assert!(matches!(
        attr::get(&c, &collector, "free_group").unwrap(),
        Value::Payload(ref payload) if std::ptr::eq(payload.descriptor(), crate::free_groups::GROUP.descriptor())
    ));
    assert!(
        c.host
            .eq(
                &run(&c, &POLYCYCLICGROUP_LENGTH, vec![pc.clone()]).unwrap(),
                &Value::int(1)
            )
            .unwrap()
    );
    assert!(matches!(
        run(&c, &POLYCYCLICGROUP_IS_PRIME_ORDER, vec![pc.clone()]).unwrap(),
        Value::Bool(true)
    ));
    slot::set_item(&c, &orders, Value::int(0), Value::int(4)).unwrap();
    assert!(matches!(
        run(&c, &POLYCYCLICGROUP_IS_PRIME_ORDER, vec![pc]).unwrap(),
        Value::Bool(false)
    ));
    slot::set_item(&c, &orders, Value::int(0), Value::int(3)).unwrap();
    let vector = run(
        &c,
        &COLLECTOR_EXPONENT_VECTOR,
        vec![collector.clone(), permutation],
    )
    .unwrap();
    assert!(
        c.host
            .eq(
                &crate::object::iter::items(&c, &vector).unwrap()[0],
                &Value::int(1)
            )
            .unwrap()
    );
    let presentation = attr::get(&c, &collector, "pc_presentation").unwrap();
    assert_eq!(slot::len(&c, &presentation).unwrap(), 1);
    let Value::Tuple(parts) = run(&c, &COLLECTOR_RELATIONS, vec![collector.clone()]).unwrap()
    else {
        panic!()
    };
    assert_eq!(slot::len(&c, &parts[0]).unwrap(), 1);
    assert_eq!(slot::len(&c, &parts[1]).unwrap(), 0);
    let observed = run(
        &c,
        &super::super::object_probes::OBJ_FIXTURE_CALL,
        vec![
            Value::str("Collector.relations"),
            Value::Tuple(vec![Value::Tuple(vec![Value::str("value"), collector])]),
            Value::Tuple(vec![]),
            Value::Bool(true),
        ],
    )
    .unwrap();
    let Value::Tuple(observed) = observed else {
        panic!("missing native observation")
    };
    assert!(
        c.host
            .eq(&observed[0], &Value::str("<native-owner-observation-v1>"))
            .unwrap()
    );
    assert!(
        c.host
            .eq(&observed[1], &Value::str("({x0**3: ()}, {})"))
            .unwrap()
    );
    // Observation did not replace or empty the authoritative dictionary.
    assert_eq!(slot::len(&c, &presentation).unwrap(), 1);
}
