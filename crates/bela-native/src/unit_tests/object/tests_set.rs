//! Native sets (`object::set`): CPython 3.14's table and algorithms over
//! CPython's hashes (strings and bytes under `PYTHONHASHSEED=0`). Every
//! expected order below is CPython's with `PYTHONHASHSEED=0`.
use crate::object::{attr, copy, export, set, slot};
use crate::{Ctx, Value};

use super::tests::{FakeRuntime, ctx, repr};

fn ints(xs: &[i64]) -> Vec<Value> {
    xs.iter().map(|&x| Value::int(x)).collect()
}

fn of(c: &Ctx<'_>, items: Vec<Value>) -> Value {
    Value::Shared(
        set::from_items(c, set::Flavor::Set, items)
            .unwrap()
            .object(),
    )
}

fn call(c: &Ctx<'_>, s: &Value, name: &str, args: Vec<Value>) -> Value {
    attr::call(c, s, name, args).unwrap()
}

fn text(c: &Ctx<'_>, v: &Value) -> String {
    repr(c, v)
}

#[test]
fn table_order_deletion_and_pop_follow_cpython() {
    let c = ctx();
    let mut items = ints(&[5, 13, 21, 1, 9, 100, -1]);
    items.push(Value::Int(num_bigint::BigInt::from(1u64 << 61).into()));
    let s = of(&c, items);
    assert_eq!(
        text(&c, &s),
        "{1, 2305843009213693952, 100, 5, 9, 13, 21, -1}"
    );
    call(&c, &s, "discard", ints(&[13]));
    call(&c, &s, "add", ints(&[29]));
    assert_eq!(
        text(&c, &s),
        "{1, 2305843009213693952, 100, 5, 9, 21, 29, -1}"
    );
    assert_eq!(text(&c, &call(&c, &s, "pop", vec![])), "1");
    assert_eq!(
        text(&c, &call(&c, &s, "pop", vec![])),
        "2305843009213693952"
    );
    assert_eq!(text(&c, &s), "{100, 5, 9, 21, 29, -1}");
}

#[test]
fn mixed_keys_hash_as_cpython_with_seed_zero() {
    let c = ctx();
    let items = vec![
        Value::str("a"),
        Value::str("b"),
        Value::str("c"),
        Value::str("dd"),
        Value::None,
        Value::Bytes(b"xy".to_vec().into()),
        Value::Tuple(vec![Value::int(1), Value::str("a")]),
        Value::Float(1.5),
    ];
    let s = of(&c, items);
    assert_eq!(
        text(&c, &s),
        "{None, (1, 'a'), b'xy', 1.5, 'b', 'c', 'a', 'dd'}"
    );
}

#[test]
fn set_algebra_builds_in_cpythons_order() {
    let c = ctx();
    let a = of(&c, ints(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]));
    let b = of(&c, ints(&[8, 9, 10, 11, 12]));
    let t = |v: Value| text(&c, &v);
    assert_eq!(
        t(call(&c, &a, "__or__", vec![b.clone()])),
        "{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12}"
    );
    assert_eq!(t(call(&c, &a, "__and__", vec![b.clone()])), "{8, 9, 10}");
    assert_eq!(
        t(call(&c, &a, "__sub__", vec![b.clone()])),
        "{1, 2, 3, 4, 5, 6, 7}"
    );
    assert_eq!(
        t(call(&c, &a, "__xor__", vec![b.clone()])),
        "{1, 2, 3, 4, 5, 6, 7, 11, 12}"
    );
    assert_eq!(
        t(call(&c, &b, "difference", vec![of(&c, ints(&[8]))])),
        "{9, 10, 11, 12}"
    );
    let list = Value::List(ints(&[9, 1, 77]));
    assert_eq!(t(call(&c, &a, "intersection", vec![list])), "{9, 1}");
    assert_eq!(
        t(call(&c, &a, "__or__", vec![Value::List(vec![])])),
        "NotImplemented"
    );
    let rel = |s: &Value, m: &str, o: Value| t(call(&c, s, m, vec![o]));
    assert_eq!(rel(&a, "issubset", b.clone()), "False");
    assert_eq!(rel(&of(&c, ints(&[8, 9])), "issubset", b.clone()), "True");
    assert_eq!(rel(&b, "issuperset", Value::List(ints(&[8, 11]))), "True");
    assert_eq!(rel(&a, "isdisjoint", of(&c, ints(&[100]))), "True");
    let range = |n: i64| ints(&(0..n).collect::<Vec<_>>());
    let u = of(&c, range(20));
    call(
        &c,
        &u,
        "difference_update",
        vec![Value::List(ints(&[0, 3, 6, 9, 12, 15, 18]))],
    );
    assert_eq!(t(u), "{1, 2, 4, 5, 7, 8, 10, 11, 13, 14, 16, 17, 19}");
    let v = of(&c, range(10));
    call(&c, &v, "update", vec![of(&c, ints(&[30, 40]))]);
    call(&c, &v, "update", vec![Value::List(ints(&[50, 3]))]);
    assert_eq!(t(v), "{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 40, 50, 30}");
    let w = of(&c, range(10));
    call(
        &c,
        &w,
        "intersection_update",
        vec![of(&c, ints(&[3, 5, 99])), Value::List(ints(&[5]))],
    );
    assert_eq!(t(w), "{5}");
    let x = of(&c, range(5));
    call(
        &c,
        &x,
        "symmetric_difference_update",
        vec![Value::List(ints(&[3, 9, 1]))],
    );
    assert_eq!(t(x), "{0, 2, 4, 9}");
}

#[test]
fn frozensets_errors_and_iteration() {
    let c = ctx();
    let f = Value::Shared(
        set::from_items(&c, set::Flavor::FrozenSet, ints(&[1, 2, 3]))
            .unwrap()
            .object(),
    );
    assert_eq!(crate::object::key::hash(&f).unwrap(), -272375401224217160);
    let empty = Value::Shared(set::new(&c, set::Flavor::FrozenSet).unwrap().object());
    assert_eq!(crate::object::key::hash(&empty).unwrap(), 133146708735736);
    assert_eq!(text(&c, &empty), "frozenset()");
    assert_eq!(text(&c, &of(&c, vec![])), "set()");
    let err = |r: crate::Result<Value>| crate::error_message(&r.err().unwrap());
    assert_eq!(
        err(attr::call(&c, &f, "add", ints(&[4]))),
        "'frozenset' object has no attribute 'add'"
    );
    let s = of(&c, ints(&[1]));
    assert!(err(crate::object::key::hash(&s).map(Value::int)).contains("unhashable type: 'set'"));
    assert_eq!(err(attr::call(&c, &s, "remove", ints(&[7]))), "7");
    call(&c, &s, "pop", vec![]);
    assert_eq!(
        err(attr::call(&c, &s, "pop", vec![])),
        "'pop from an empty set'"
    );
    // A frozenset in a set, by its hash; set == frozenset by contents.
    let outer = of(&c, vec![f.clone()]);
    let probe = Value::Shared(
        set::from_items(&c, set::Flavor::FrozenSet, ints(&[3, 2, 1]))
            .unwrap()
            .object(),
    );
    assert!(slot::contains(&c, &outer, &probe).unwrap());
    assert!(crate::object::compare::equal(&c, &of(&c, ints(&[1, 2, 3])), &f).unwrap());
    // Iteration: a size change raises once, then the iterator is exhausted.
    let s = of(&c, ints(&[1, 2]));
    let it = crate::object::iter::of(&c, &s).unwrap();
    let Value::Iter(cell) = &it else {
        panic!("iterator")
    };
    let next = || (cell.lock().unwrap())();
    assert_eq!(text(&c, &next().unwrap().unwrap()), "1");
    call(&c, &s, "add", ints(&[3]));
    assert_eq!(
        crate::error_message(&next().err().unwrap()),
        "Set changed size during iteration"
    );
    // Sticky, as CPython's `si_used = -1`: it keeps raising.
    assert_eq!(
        crate::error_message(&next().err().unwrap()),
        "Set changed size during iteration"
    );
    // Copies: a frozenset's copy is itself; deepcopy builds a new set.
    let same =
        |a: &Value, b: &Value| matches!((a, b), (Value::Shared(x), Value::Shared(y)) if x.is(y));
    assert!(same(&copy::shallow(&c, &f).unwrap(), &f));
    let d = copy::deep(&c, &s).unwrap();
    assert!(!same(&d, &s) && text(&c, &d) == text(&c, &s));
}

#[test]
fn native_sets_export_with_their_component() {
    let runtime = FakeRuntime;
    let c = Ctx::new(bela_core::Context::global(), &runtime);
    // Natively built (no runtime), then exported; the fake runtime has no
    // sets, so the whole export fails before any node is published.
    let s = of(&ctx(), ints(&[1]));
    let l = Value::Shared(crate::object::list::new(vec![s.clone()]).object());
    assert!(export::export(&c, &l).is_err());
    assert!(set::host(&set::of(&s).unwrap()).unwrap().is_none());
    assert!(
        crate::object::list::host(&crate::object::list::of(&l).unwrap())
            .unwrap()
            .is_none()
    );
}

#[test]
fn review_fixes_for_sets() {
    let c = ctx();
    // An update keeps the items hashed before a failure (CPython's prefix).
    let s = of(&c, vec![]);
    let bad = Value::List(vec![
        Value::int(1),
        Value::Shared(crate::object::list::new(vec![]).object()),
    ]);
    assert!(attr::call(&c, &s, "update", vec![bad]).is_err());
    assert_eq!(text(&c, &s), "{1}");
    // Intersection with a one-shot iterator consumes it once.
    let one_shot = crate::object::iter::of(
        &c,
        &Value::Shared(crate::object::list::new(ints(&[1])).object()),
    )
    .unwrap();
    assert_eq!(
        text(
            &c,
            &call(&c, &of(&c, ints(&[1])), "intersection", vec![one_shot])
        ),
        "{1}"
    );
    // A set holding an instance is not exported (its runtime hash could run
    // user code on a provisional candidate).
    let runtime = FakeRuntime;
    let rc = Ctx::new(bela_core::Context::global(), &runtime);
    let spec = crate::object::class::spec("sympy.codegen.rewriting.Optimization").unwrap();
    let inst = Value::Shared(crate::object::instance::new(spec, spec.identity()).object());
    let holder = of(&c, vec![inst]);
    let err = export::export(&rc, &holder).err().unwrap();
    assert!(
        crate::error_message(&err).contains("element"),
        "{}",
        crate::error_message(&err)
    );
    // A Native-born frozenset hashes and compares from its immutable
    // contents (no lock on it).
    let f = Value::Shared(
        set::from_items(&c, set::Flavor::FrozenSet, ints(&[1, 2]))
            .unwrap()
            .object(),
    );
    assert!(set::frozen(&f).is_some());
}

/// Object-E review §9: native string hashes are seed zero, and an ASCII
/// str hashes as its bytes (as in CPython), whatever runtime is installed.
#[test]
fn native_string_hashes_are_seed_zero() {
    let s = crate::object::key::hash(&Value::str("a")).unwrap();
    assert_eq!(s, 4644417185603328019);
    assert_eq!(
        crate::object::key::hash(&Value::Bytes(b"a".to_vec().into())).unwrap(),
        s
    );
}
