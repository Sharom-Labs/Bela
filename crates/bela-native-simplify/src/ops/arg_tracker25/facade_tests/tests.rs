use super::*;
use crate::object::base;

#[test]
fn canonical_tracker_removal_retains_aliases_and_prefix_errors() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let owner = base::construct(
        &c,
        &Value::ClassIdentity(super::super::arg_tracker20::CLASS.identity()),
        vec![Value::List(vec![Value::Expr(
            c.core
                .add_unevaluated(vec![c.core.symbol("x"), c.core.symbol("y")])
                .unwrap(),
        )])],
        vec![],
    )
    .unwrap();
    let inverse = attr::get(&c, &owner, "arg_to_funcset").unwrap();
    let forward = attr::get(&c, &owner, "func_to_argset").unwrap();
    let first = slot::get_item(&c, &inverse, &Value::int(0)).unwrap();
    attr::call(&c, &owner, "stop_arg_tracking", vec![Value::int(0)]).unwrap();
    assert_eq!(slot::len(&c, &first).unwrap(), 0);
    let current = attr::get(&c, &owner, "arg_to_funcset").unwrap();
    assert!(c.host.same_object(&inverse, &current));
    let args = slot::get_item(&c, &forward, &Value::int(0)).unwrap();
    assert_eq!(slot::len(&c, &args).unwrap(), 2);
    assert!(attr::call(&c, &owner, "stop_arg_tracking", vec![Value::int(0)]).is_err());
}
