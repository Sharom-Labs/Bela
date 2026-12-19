use super::*;

#[test]
fn complete_canonical_owner_and_live_value_table() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let functions = Value::List(vec![
        Value::Expr(
            c.core
                .add_unevaluated(vec![c.core.symbol("x"), c.core.symbol("y")])
                .unwrap(),
        ),
        Value::Expr(
            c.core
                .add_unevaluated(vec![c.core.symbol("y"), c.core.symbol("z")])
                .unwrap(),
        ),
    ]);
    let owner = base::construct(
        &c,
        &Value::ClassIdentity(CLASS.identity()),
        vec![functions],
        vec![],
    )
    .unwrap();
    let numbers = attr::get(&c, &owner, "value_numbers").unwrap();
    assert_eq!(slot::len(&c, &numbers).unwrap(), 3);
    let forward = attr::get(&c, &owner, "func_to_argset").unwrap();
    let first = slot::get_item(&c, &forward, &Value::int(0)).unwrap();
    assert_eq!(iter::items(&c, &first).unwrap().len(), 2);
    let inverse = attr::get(&c, &owner, "arg_to_funcset").unwrap();
    let middle = slot::get_item(&c, &inverse, &Value::int(1)).unwrap();
    let indices = iter::items(&c, &middle).unwrap();
    assert_eq!(
        indices
            .iter()
            .map(|v| v.py_repr().unwrap())
            .collect::<Vec<_>>(),
        ["0", "1"]
    );
    let result = attr::call(
        &c,
        &owner,
        "get_args_in_value_order",
        vec![Value::List(vec![Value::int(2), Value::int(0)])],
    )
    .unwrap();
    assert_eq!(
        iter::items(&c, &result)
            .unwrap()
            .iter()
            .map(|v| v.py_repr().unwrap())
            .collect::<Vec<_>>(),
        ["x", "z"]
    );
    let values = attr::get(&c, &owner, "value_number_to_value").unwrap();
    slot::set_item(
        &c,
        &values,
        Value::int(0),
        Value::Expr(c.core.symbol("changed")),
    )
    .unwrap();
    let result = attr::call(
        &c,
        &owner,
        "get_args_in_value_order",
        vec![Value::List(vec![Value::int(0)])],
    )
    .unwrap();
    assert_eq!(
        iter::items(&c, &result).unwrap()[0].py_repr().unwrap(),
        "changed"
    );
    let number = attr::call(
        &c,
        &owner,
        "get_or_add_value_number",
        vec![Value::Expr(c.core.symbol("w"))],
    )
    .unwrap();
    assert_eq!(number.py_repr().unwrap(), "3");
    assert_eq!(slot::len(&c, &values).unwrap(), 4);
}
