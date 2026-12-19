//! Object-K: the native `defaultdict` layout (contract A7.8) and its proof
//! family, `ClassFactRegistry`. Expected values are CPython 3.14's.
use crate::class_identity::Identity;
use crate::object::{attr, callable, class, copy, dict, init, repr, set, slot, state};
use crate::op::{Ty, pos};
use crate::{NativeError, Op, Value};

use super::tests::ctx;

fn show(v: &Value) -> String {
    repr::of(&ctx(), v).unwrap()
}

fn int_dict() -> Value {
    Value::Shared(dict::new_default(Value::Builtin("int")).object())
}

#[test]
fn a_missing_key_runs_the_factory_and_stores_its_result() {
    // d = defaultdict(int); d['a'] -> 0, stored; d.get('b') and 'b' in d do not insert.
    let c = ctx();
    let d = int_dict();
    assert_eq!(
        show(&slot::get_item(&c, &d, &Value::str("a")).unwrap()),
        "0"
    );
    assert_eq!(show(&d), "defaultdict(<class 'int'>, {'a': 0})");
    let state = dict::of(&d).unwrap();
    assert_eq!(
        show(&dict::get(&c, &state, &Value::str("b"), Value::None).unwrap()),
        "None"
    );
    assert!(!slot::contains(&c, &d, &Value::str("b")).unwrap());
    assert_eq!(dict::len(&c, &state).unwrap(), 1);
    // d.__missing__('m') inserts too.
    attr::call(&c, &d, "__missing__", vec![Value::str("m")]).unwrap();
    assert_eq!(dict::len(&c, &state).unwrap(), 2);
}

#[test]
fn no_factory_raises_key_error() {
    // defaultdict()['x'] -> KeyError('x'); repr defaultdict(None, {}).
    let c = ctx();
    let d = Value::Shared(dict::new_default(Value::None).object());
    let e = slot::get_item(&c, &d, &Value::str("x")).unwrap_err();
    assert!(matches!(e, NativeError::Key { .. }));
    assert_eq!(show(&d), "defaultdict(None, {})");
}

#[test]
fn default_factory_is_a_writable_attribute() {
    let c = ctx();
    let d = int_dict();
    assert!(matches!(
        attr::get(&c, &d, "default_factory").unwrap(),
        Value::Builtin("int")
    ));
    attr::set(&c, &d, "default_factory", Value::Builtin("list")).unwrap();
    let item = slot::get_item(&c, &d, &Value::int(1)).unwrap();
    assert_eq!(show(&item), "[]");
    assert_eq!(show(&d), "defaultdict(<class 'list'>, {1: []})");
}

#[test]
fn builtin_factories_make_fresh_values() {
    let c = ctx();
    for (factory, text) in [
        ("frozenset", "frozenset()"),
        ("set", "set()"),
        ("dict", "{}"),
        ("tuple", "()"),
        ("str", "''"),
    ] {
        let d = Value::Shared(dict::new_default(Value::Builtin(factory)).object());
        assert_eq!(show(&slot::get_item(&c, &d, &Value::int(0)).unwrap()), text);
    }
}

static SEVEN: Op = Op::function(
    "_defaultdict_test_seven",
    "tests.seven",
    &[pos("captures", Ty::Any)],
    Ty::Any,
    |_, _| Ok(Value::int(7)),
);

#[test]
fn a_local_function_factory_is_called() {
    // defaultdict(lambda: 7)
    let c = ctx();
    let f = callable::function(callable::Function {
        op: &SEVEN,
        captures: Value::Tuple(Vec::new()),
        capture_names: &[],
        defaults: Vec::new(),
        name: "<lambda>",
        qualname: "f.<locals>.<lambda>",
        module: "tests",
    });
    let d = init::default_dict(&c, &[f], &[]).unwrap();
    assert_eq!(show(&slot::get_item(&c, &d, &Value::int(0)).unwrap()), "7");
}

#[test]
fn constructor_checks_the_factory_and_takes_dict_arguments() {
    // defaultdict(1) -> TypeError; defaultdict(int, {'a': 1}, b=2).
    let c = ctx();
    let e = init::default_dict(&c, &[Value::int(1)], &[]).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "first argument must be callable or None"
    );
    let d = init::default_dict(
        &c,
        &[
            Value::Builtin("int"),
            Value::Dict(vec![(Value::str("a"), Value::int(1))]),
        ],
        &[("b".into(), Value::int(2))],
    )
    .unwrap();
    assert_eq!(show(&d), "defaultdict(<class 'int'>, {'a': 1, 'b': 2})");
    let empty = init::default_dict(&c, &[], &[]).unwrap();
    assert_eq!(show(&empty), "defaultdict(None, {})");
}

#[test]
fn copies_keep_the_factory() {
    let c = ctx();
    let d = int_dict();
    slot::get_item(&c, &d, &Value::str("a")).unwrap();
    for copied in [copy::shallow(&c, &d).unwrap(), copy::deep(&c, &d).unwrap()] {
        assert_eq!(show(&copied), "defaultdict(<class 'int'>, {'a': 0})");
        slot::get_item(&c, &copied, &Value::str("z")).unwrap();
        assert_eq!(dict::len(&c, &dict::of(&copied).unwrap()).unwrap(), 2);
    }
    assert_eq!(dict::len(&c, &dict::of(&d).unwrap()).unwrap(), 1);
    // dict.copy() of a defaultdict is a defaultdict.
    let copied = attr::call(&c, &d, "copy", vec![]).unwrap();
    assert_eq!(show(&copied), "defaultdict(<class 'int'>, {'a': 0})");
}

#[test]
fn state_records_round_trip_the_factory() {
    let c = ctx();
    let d = int_dict();
    slot::get_item(&c, &d, &Value::str("a")).unwrap();
    let record = state::to_state(&c, &d).unwrap();
    let back = state::from_state(&c, &record).unwrap();
    assert_eq!(show(&back), "defaultdict(<class 'int'>, {'a': 0})");
    assert_eq!(
        show(&slot::get_item(&c, &back, &Value::str("q")).unwrap()),
        "0"
    );
}

#[test]
fn class_fact_registry_registers_through_its_defaultdicts() {
    // r = ClassFactRegistry(); r.register(cls)(f) is f; r.singlefacts[cls] == frozenset({f}).
    let c = ctx();
    let spec = class::spec("sympy.assumptions.sathandlers.ClassFactRegistry").unwrap();
    let r = Identity::construct(&spec.identity(), &c, &[], &[]).unwrap();
    let single = attr::get(&c, &r, "singlefacts").unwrap();
    assert_eq!(show(&single), "defaultdict(<class 'frozenset'>, {})");
    let cls = Value::str("Mul");
    let f = Value::str("fact");
    let decorator = attr::call(&c, &r, "register", vec![cls.clone()]).unwrap();
    let back = c.host.call_object(&decorator, vec![f.clone()]).unwrap();
    assert_eq!(show(&back), "'fact'");
    let facts = slot::get_item(&c, &single, &cls).unwrap();
    let facts = set::of(&facts).unwrap();
    assert_eq!(set::flavor(&facts).unwrap(), set::Flavor::FrozenSet);
    assert!(set::contains(&c, &facts, &f).unwrap());
    // multiregister(a, b)(g) adds g under both classes.
    let g = Value::str("other");
    let decorator = attr::call(
        &c,
        &r,
        "multiregister",
        vec![Value::str("A"), Value::str("B")],
    )
    .unwrap();
    c.host.call_object(&decorator, vec![g.clone()]).unwrap();
    let multi = attr::get(&c, &r, "multifacts").unwrap();
    assert_eq!(dict::len(&c, &dict::of(&multi).unwrap()).unwrap(), 2);
    assert_eq!(
        show(&multi),
        "defaultdict(<class 'frozenset'>, {'A': frozenset({'other'}), 'B': frozenset({'other'})})"
    );
    // A second registration under the same class unions.
    let decorator = attr::call(&c, &r, "register", vec![cls.clone()]).unwrap();
    c.host.call_object(&decorator, vec![g]).unwrap();
    let facts = slot::get_item(&c, &single, &cls).unwrap();
    assert_eq!(set::items(&c, &set::of(&facts).unwrap()).unwrap().len(), 2);
}
