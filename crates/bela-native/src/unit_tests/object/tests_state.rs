//! Structural state transfer (A5, A8 rows 16 and 44): records, rebuilt
//! graphs, aliases, cycles and rejections.
use std::sync::Arc;

use crate::object::state::{from_state, to_state};
use crate::object::{attr, class, dict, instance, list, set, slot};
use crate::{Ctx, Value};

use super::tests::ctx;

fn same(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Shared(x), Value::Shared(y)) if x.is(y))
}

fn round(c: &Ctx<'_>, v: &Value) -> Value {
    from_state(c, &to_state(c, v).unwrap()).unwrap()
}

fn construct(c: &Ctx<'_>, key: &str, args: &[Value]) -> Value {
    let spec = class::spec(key).unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, args, &[]).unwrap()
}

fn err(r: crate::Result<Value>) -> String {
    crate::error_message(&r.err().unwrap())
}

#[test]
fn aliases_cycles_and_snapshots() {
    let c = ctx();
    let a = Value::Shared(list::new(vec![Value::int(1)]).object());
    let root = list::new(vec![a.clone(), a.clone()]);
    let rv = Value::Shared(root.object());
    list::append(&root, rv.clone()).unwrap();
    let record = to_state(&c, &rv).unwrap();
    // The record is a snapshot: later source changes do not reach it.
    list::append(&list::of(&a).unwrap(), Value::int(2)).unwrap();
    let r = from_state(&c, &record).unwrap();
    let items = list::items(&list::of(&r).unwrap()).unwrap();
    assert!(same(&items[0], &items[1]) && same(&items[2], &r));
    assert!(!same(&items[0], &a));
    assert_eq!(items[0].py_repr().unwrap(), "[1]");
    list::clear(&root).unwrap();
    list::clear(&list::of(&r).unwrap()).unwrap();
}

#[test]
fn keys_instances_and_their_dicts() {
    let c = ctx();
    let fc = construct(&c, "sympy.ntheory.factor_.FactorCache", &[Value::int(3)]);
    slot::set_item(&c, &fc, Value::int(15), Value::int(5)).unwrap();
    let vars = Value::Shared(
        instance::dict(&instance::of(&fc).unwrap())
            .unwrap()
            .object(),
    );
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, Value::int(7), fc.clone()).unwrap();
    dict::set_item(
        &c,
        &d,
        Value::Tuple(vec![Value::int(1), Value::str("a")]),
        vars.clone(),
    )
    .unwrap();
    // A literal ('ref', 0) tuple stays a tuple.
    let literal = Value::Tuple(vec![Value::str("ref"), Value::int(0)]);
    dict::set_item(&c, &d, Value::str("lit"), literal).unwrap();
    let r = round(&c, &Value::Shared(d.object()));
    let rd = dict::of(&r).unwrap();
    let a = dict::get_item(&c, &rd, &Value::int(7)).unwrap();
    let rv = dict::get_item(&c, &rd, &Value::Tuple(vec![Value::int(1), Value::str("a")])).unwrap();
    // `[a, vars(a)]` keeps its alias.
    let rvars = Value::Shared(instance::dict(&instance::of(&a).unwrap()).unwrap().object());
    assert!(same(&rv, &rvars));
    assert_eq!(
        attr::call(&c, &a, "get", vec![Value::int(15)])
            .unwrap()
            .py_repr()
            .unwrap(),
        "5"
    );
    assert_eq!(
        dict::get_item(&c, &rd, &Value::str("lit"))
            .unwrap()
            .py_repr()
            .unwrap(),
        "('ref', 0)"
    );
    assert!(!same(&a, &fc));
}

#[test]
fn layouts_sets_and_basic_nodes() {
    let c = ctx();
    let q = construct(
        &c,
        "sympy.algebras.quaternion.Quaternion",
        &[1, 2, 3, 4].map(Value::int),
    );
    attr::call(&c, &q, "set_norm", vec![Value::None]).unwrap();
    let de = construct(&c, "sympy.integrals.risch.DecrementLevel", &[q.clone()]);
    let s = construct(&c, "sympy.series.gruntz.SubsSet", &[]);
    slot::set_item(&c, &s, Value::int(1), de.clone()).unwrap();
    let f = Value::Shared(
        set::from_items(&c, set::Flavor::FrozenSet, vec![Value::int(2)])
            .unwrap()
            .object(),
    );
    let st = Value::Shared(
        set::from_items(&c, set::Flavor::Set, vec![f, Value::int(3)])
            .unwrap()
            .object(),
    );
    let root = Value::Shared(list::new(vec![s, st.clone()]).object());
    let r = round(&c, &root);
    let items = list::items(&list::of(&r).unwrap()).unwrap();
    let rde = slot::get_item(&c, &items[0], &Value::int(1)).unwrap();
    let rq = attr::get(&c, &rde, "DE").unwrap();
    assert!(crate::object::key::equal(&rq, &q) && !same(&rq, &q));
    assert_eq!(
        attr::get(&c, &rq, "_norm").unwrap().py_repr().unwrap(),
        "None"
    );
    assert_eq!(items[1].py_repr().unwrap(), st.py_repr().unwrap());
}

#[test]
fn malformed_records_are_rejected() {
    let c = ctx();
    let node = |id: i64, key: &str, payload: Vec<Value>| {
        Value::Tuple(vec![Value::int(id), Value::str(key), Value::Tuple(payload)])
    };
    let graph = |schema: i64, nodes: Vec<Value>| {
        Value::Tuple(vec![Value::int(schema), Value::Tuple(nodes)])
    };
    let r = |id: i64| Value::Tuple(vec![Value::str("ref"), Value::int(id)]);
    assert!(err(from_state(&c, &graph(2, vec![]))).contains("unsupported schema"));
    assert!(
        err(from_state(
            &c,
            &graph(1, vec![node(1, "builtins.list", vec![])])
        ))
        .contains("no root")
    );
    assert!(
        err(from_state(&c, &graph(1, vec![node(0, "x.Nope", vec![])]))).contains("unknown class")
    );
    assert!(
        err(from_state(
            &c,
            &graph(1, vec![node(0, "builtins.list", vec![r(5)])])
        ))
        .contains("dangling")
    );
    let dup = graph(
        1,
        vec![
            node(0, "builtins.list", vec![]),
            node(0, "builtins.list", vec![]),
        ],
    );
    assert!(err(from_state(&c, &dup)).contains("duplicate"));
    // Runtime-only values are refused at every depth, both ways.
    let foreign = Value::Foreign(Arc::new(0usize));
    let inner = list::new(vec![Value::Tuple(vec![foreign.clone()])]);
    let outer = Value::Shared(list::new(vec![Value::Shared(inner.object())]).object());
    assert!(err(to_state(&c, &outer)).contains("runtime object"));
    let tagged = Value::Tuple(vec![Value::str("value"), foreign]);
    assert!(
        err(from_state(
            &c,
            &graph(1, vec![node(0, "builtins.list", vec![tagged])])
        ))
        .contains("runtime object")
    );
}
