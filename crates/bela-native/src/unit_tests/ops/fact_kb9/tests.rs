use super::*;
use crate::class_identity::Identity;

#[test]
fn native_alpha_closure_and_live_contradiction_arguments() {
    let c = crate::protocols::native_ctx();
    let make = |rules| Identity::construct(&CLASS.identity(), &c, &[rules], &[]).unwrap();
    let rules = make(Value::None);
    let route = Value::Tuple(vec![Value::str("a"), Value::Bool(true)]);
    let implication = Value::Tuple(vec![Value::str("b"), Value::Bool(true)]);
    attr::set(
        &c,
        &rules,
        "full_implications",
        Value::Dict(vec![(route.clone(), Value::List(vec![implication]))]),
    )
    .unwrap();
    attr::set(
        &c,
        &rules,
        "beta_triggers",
        Value::Dict(vec![(route.clone(), Value::List(vec![]))]),
    )
    .unwrap();
    attr::set(&c, &rules, "beta_rules", Value::List(vec![])).unwrap();
    let dict_kb = make(rules.clone());
    attr::call(
        &c,
        &dict_kb,
        "deduce_all_facts",
        vec![Value::Dict(vec![(Value::str("a"), Value::Bool(true))])],
    )
    .unwrap();
    assert_eq!(slot::len(&c, &dict_kb).unwrap(), 2);
    let kb = make(rules);
    attr::call(&c, &kb, "deduce_all_facts", vec![Value::List(vec![route])]).unwrap();
    assert_eq!(slot::len(&c, &kb).unwrap(), 2);
    let text = attr::call(&c, &kb, "__str__", vec![]).unwrap();
    assert!(matches!(text, Value::Str(s) if s.as_ref() == "{\n\ta: True,\n\tb: True}"));
    let error =
        attr::call(&c, &kb, "_tell", vec![Value::str("b"), Value::Bool(false)]).unwrap_err();
    let NativeError::Raised {
        class,
        args,
        message,
        ..
    } = error
    else {
        panic!("source exception")
    };
    assert_eq!(class, "InconsistentAssumptions");
    assert_eq!(args.len(), 3);
    assert!(c.host.same_object(&args[0], &kb));
    assert_eq!(message, "{\n\ta: True,\n\tb: True}, b=False");
}
