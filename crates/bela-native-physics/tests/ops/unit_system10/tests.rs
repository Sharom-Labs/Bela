use super::*;
#[allow(unused_imports)]
use bela_physics::prelude::*;
#[test]
fn native_plain_unit_system_fields_aliases_and_registry() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let system = base::construct(
        &c,
        &Value::ClassIdentity(CLASS.identity()),
        vec![Value::Tuple(vec![Value::int(1)])],
        vec![("name".into(), Value::str("native_registry_probe"))],
    )
    .unwrap();
    assert_eq!(
        attr::get(&c, &system, "name").unwrap().py_repr().unwrap(),
        "'native_registry_probe'"
    );
    assert!(matches!(
        attr::get(&c, &system, "_dimension_system").unwrap(),
        Value::None
    ));
    let found = slot::get_item(
        &c,
        &registry(&c).unwrap(),
        &Value::str("native_registry_probe"),
    )
    .unwrap();
    assert!(c.host.same_object(&found, &system));
}

fn call(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Value {
    op.run(c, &crate::bind::<String>(op, values, vec![]).unwrap())
        .unwrap()
}

#[test]
fn native_configured_default_quantity_flags_and_collection() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let quantity = |name: &str, physical, prefixed| {
        let name = c.core.symbol(name);
        Value::Expr(
            c.core
                .unit_quantity(physical, &name, &name, [None; 4], prefixed)
                .unwrap(),
        )
    };
    let q = quantity("native_unit_system10", false, false);
    let prefixed = quantity("native_unit_system10_prefixed", false, true);
    let constant = quantity("native_unit_system10_constant", true, false);
    let dim = dimension(&c, Value::Expr(c.core.symbol("native_length"))).unwrap();
    let ds = call(
        &c,
        &super::super::dimension_queries::SYSTEM_NEW,
        vec![
            Value::List(vec![dim.clone()]),
            Value::List(vec![]),
            Value::Dict(vec![]),
        ],
    );
    // Configure the existing full DimensionSystem fixture through its
    // record service; generic instance setattr is not its legacy interface.
    let Value::Shared(handle) = &ds else {
        unreachable!()
    };
    let state = handle.typed::<crate::record::Record>().unwrap();
    crate::record::set(
        &state,
        "_quantity_dimension_map".into(),
        Value::Dict(vec![(q.clone(), dim.clone())]),
    )
    .unwrap();
    crate::record::set(
        &state,
        "_quantity_scale_factors".into(),
        Value::Dict(vec![(q.clone(), Value::int(3))]),
    )
    .unwrap();
    let system = base::construct(
        &c,
        &Value::ClassIdentity(CLASS.identity()),
        vec![Value::Tuple(vec![q.clone()])],
        vec![
            ("name".into(), Value::str("SI")),
            ("dimension_system".into(), ds),
        ],
    )
    .unwrap();
    let default = call(&c, &GET_DEFAULT, vec![]);
    assert!(c.host.same_object(&default, &system));
    let collected = call(&c, &COLLECT, vec![system.clone(), q.clone()]);
    let (factor, actual_dim) = pair(&c, collected).unwrap();
    assert!(crate::native_eq(&factor, &Value::int(3)));
    assert!(crate::native_eq(&actual_dim, &dim));
    attr::set(
        &c,
        &system,
        "_units",
        Value::Tuple(vec![q.clone(), prefixed, constant]),
    )
    .unwrap();
    let selected = call(&c, &NON_PREFIXED, vec![system.clone()]);
    assert_eq!(slot::len(&c, &selected).unwrap(), 1);
    assert!(slot::contains(&c, &selected, &q).unwrap());
    let extended = call(&c, &EXTEND, vec![system, Value::Tuple(vec![Value::int(2)])]);
    assert_eq!(
        slot::len(&c, &attr::get(&c, &extended, "_base_units").unwrap()).unwrap(),
        2
    );
}
