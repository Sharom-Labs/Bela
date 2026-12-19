//! Native behaviour of the object model (matrix rows marked R in A8).
use std::sync::{Arc, Mutex};

use crate::object::{attr, class, copy, dict, export, instance, key, list, slot};
use crate::{Ctx, Host, NativeError, NativeHost, Value};
use bela_core::Error;

pub fn ctx() -> Ctx<'static> {
    Ctx::new(bela_core::Context::global(), &NativeHost)
}

fn factor_cache(c: &Ctx<'_>, maxsize: Value) -> Value {
    let spec = class::spec("sympy.ntheory.factor_.FactorCache").unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, &[maxsize], &[]).unwrap()
}

pub fn repr(c: &Ctx<'_>, v: &Value) -> String {
    crate::object::repr::of(c, v).unwrap()
}

fn list_of(items: Vec<Value>) -> Value {
    Value::Shared(list::new(items).object())
}

fn same(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Shared(x), Value::Shared(y)) if x.is(y))
}

#[test]
fn factor_cache_fills_evicts_and_aliases() {
    let c = ctx();
    let fc = factor_cache(&c, Value::int(2));
    let cache = attr::get(&c, &fc, "_cache").unwrap();
    assert_eq!(repr(&c, &cache), "OrderedDict()");
    let factors = list_of(vec![Value::int(3), Value::int(5)]);
    attr::call(&c, &fc, "add", vec![Value::int(15), factors]).unwrap();
    assert_eq!(repr(&c, &cache), "OrderedDict({15: 5, 3: 3})");
    // `get` moves 15 to the end; a third key evicts the oldest (3).
    attr::call(&c, &fc, "get", vec![Value::int(15)]).unwrap();
    slot::set_item(&c, &fc, Value::int(35), Value::int(7)).unwrap();
    assert_eq!(repr(&c, &cache), "OrderedDict({15: 5, 35: 7})");
    attr::set(&c, &fc, "maxsize", Value::int(1)).unwrap();
    assert_eq!(repr(&c, &cache), "OrderedDict({35: 7})");
    // cache_clear rebinds `_cache`; the old alias keeps its contents.
    attr::call(&c, &fc, "cache_clear", vec![]).unwrap();
    let fresh = attr::get(&c, &fc, "_cache").unwrap();
    assert_eq!(repr(&c, &fresh), "OrderedDict()");
    assert_eq!(repr(&c, &cache), "OrderedDict({35: 7})");
    // vars(fc) is the instance dict itself, in insertion order.
    let vars = instance::dict(&instance::of(&fc).unwrap()).unwrap();
    let names: Vec<_> = dict::items(&c, &vars)
        .unwrap()
        .into_iter()
        .map(|(k, _)| repr(&c, &k))
        .collect();
    assert_eq!(names, ["'_cache'", "'_maxsize'"]);
    assert_eq!(slot::len(&c, &fc).unwrap(), 0);
}

#[test]
fn factor_cache_errors_match_sympy() {
    let c = ctx();
    let fc = factor_cache(&c, Value::None);
    let err = slot::set_item(&c, &fc, Value::int(15), Value::int(4))
        .err()
        .unwrap();
    assert!(
        matches!(err, NativeError::Core(Error::InvalidArgument(ref m)) if m == "4 is not a prime factor of 15")
    );
    let err = slot::get_item(&c, &fc, &Value::int(91)).err().unwrap();
    assert!(matches!(err, NativeError::Key { ref message, .. } if message == "91 does not exist."));
    let err = slot::del_item(&c, &fc, &Value::int(91)).err().unwrap();
    assert!(matches!(err, NativeError::Key { ref message, .. } if message == "91 does not exist."));
    let err = attr::set(&c, &fc, "maxsize", Value::int(0)).err().unwrap();
    assert!(
        matches!(err, NativeError::Core(Error::InvalidArgument(ref m)) if m == "maxsize must be None or a non-negative integer.")
    );
    let err = attr::get(&c, &fc, "missing").err().unwrap();
    assert!(
        matches!(err, NativeError::Core(Error::Attribute(ref m)) if m == "'FactorCache' object has no attribute 'missing'")
    );
}

#[test]
fn ordinary_lookup_and_special_methods_differ() {
    let c = ctx();
    let fc = factor_cache(&c, Value::None);
    // An instance attribute shadows an ordinary method call ...
    attr::set(&c, &fc, "get_external", Value::int(0)).unwrap();
    assert!(attr::call(&c, &fc, "get_external", vec![Value::int(77)]).is_err());
    attr::del(&c, &fc, "get_external").unwrap();
    let none = attr::call(&c, &fc, "get_external", vec![Value::int(77)]).unwrap();
    assert!(none.is_none());
    // ... but never an implicit special method.
    attr::set(&c, &fc, "__setitem__", Value::int(0)).unwrap();
    slot::set_item(&c, &fc, Value::int(15), Value::int(5)).unwrap();
    let got = slot::get_item(&c, &fc, &Value::int(15)).unwrap();
    assert_eq!(repr(&c, &got), "5");
}

#[test]
fn inputs_come_back_as_given() {
    let c = ctx();
    let fc = factor_cache(&c, Value::Float(1.5));
    // `get(3.0)` returns the argument itself (3 is in the sieve).
    let got = attr::call(&c, &fc, "get", vec![Value::Float(3.0)]).unwrap();
    assert!(matches!(got, Value::Float(x) if x == 3.0));
    let got = attr::call(&c, &fc, "get", vec![Value::int(91), Value::str("absent")]).unwrap();
    assert_eq!(repr(&c, &got), "'absent'");
    assert_eq!(repr(&c, &attr::get(&c, &fc, "maxsize").unwrap()), "1.5");
}

#[test]
fn keys_hash_and_collide_as_in_python() {
    let c = ctx();
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, Value::int(1), Value::str("a")).unwrap();
    dict::set_item(&c, &d, Value::Float(1.0), Value::str("b")).unwrap();
    dict::set_item(&c, &d, Value::Bool(true), Value::str("c")).unwrap();
    // One entry; the first key object is kept.
    assert_eq!(dict::repr(&c, &d).unwrap(), "{1: 'c'}");
    // A SymPy Integer finds the int key natively.
    let fifteen = Value::Expr(bela_core::Context::global().integer(bela_core::Integer::from(15)));
    dict::set_item(&c, &d, Value::int(15), Value::int(5)).unwrap();
    assert!(dict::contains(&c, &d, &fifteen).unwrap());
    // Unhashable keys fail before insertion, even into an empty dict.
    let empty = dict::new(dict::Flavor::Dict);
    let err = dict::set_item(&c, &empty, list_of(vec![]), Value::None)
        .err()
        .unwrap();
    assert!(matches!(err, NativeError::Core(Error::Type(ref m)) if m == "unhashable type: 'list'"));
    assert_eq!(dict::len(&c, &empty).unwrap(), 0);
    assert!(!key::export_safe(&fifteen));
}

#[test]
fn list_errors_nested_equality_and_recursive_repr() {
    let c = ctx();
    let l = list::new(vec![]);
    let msg = |e: NativeError| match e {
        NativeError::Core(Error::Index(m)) => m,
        other => panic!("{other:?}"),
    };
    assert_eq!(msg(list::pop(&l, -1).err().unwrap()), "pop from empty list");
    list::append(&l, Value::int(1)).unwrap();
    assert_eq!(
        msg(list::get_item(&l, 3).err().unwrap()),
        "list index out of range"
    );
    assert_eq!(
        msg(list::set_item(&l, -5, Value::None).err().unwrap()),
        "list assignment index out of range"
    );
    assert_eq!(
        msg(list::pop(&l, 4).err().unwrap()),
        "pop index out of range"
    );
    let err = list::remove(&c, &l, &Value::int(9)).err().unwrap();
    assert!(
        matches!(err, NativeError::Core(Error::InvalidArgument(ref m)) if m == "list.remove(x): x not in list")
    );
    // Distinct but equal inner lists compare equal through the outer lists.
    let a = list::new(vec![list_of(vec![Value::int(1)])]);
    let b = list::new(vec![list_of(vec![Value::int(1)])]);
    assert!(list::equal(&c, &a, &b).unwrap());
    // `l.append(l)` prints `[1, [...]]`, also through the protocol table.
    let handle = Value::Shared(l.object());
    list::append(&l, handle.clone()).unwrap();
    assert_eq!(repr(&c, &handle), "[1, [...]]");
    assert_eq!(handle.py_repr().unwrap(), "[1, [...]]");
    assert_eq!(NativeHost.sequence_len(&handle).unwrap(), 2);
    // Documented A3.3 limit: the caller breaks a pure engine cycle.
    list::clear(&l).unwrap();
}

#[test]
fn shallow_copy_shares_containers_deep_copy_does_not() {
    let c = ctx();
    let fc = factor_cache(&c, Value::None);
    slot::set_item(&c, &fc, Value::int(15), Value::int(5)).unwrap();
    let shallow = copy::shallow(&c, &fc).unwrap();
    let deep = copy::deep(&c, &fc).unwrap();
    let cache = attr::get(&c, &fc, "_cache").unwrap();
    assert!(same(&cache, &attr::get(&c, &shallow, "_cache").unwrap()));
    let deep_cache = attr::get(&c, &deep, "_cache").unwrap();
    assert!(!same(&cache, &deep_cache));
    slot::set_item(&c, &shallow, Value::int(21), Value::int(7)).unwrap();
    assert_eq!(repr(&c, &cache), "OrderedDict({15: 5, 21: 7})");
    assert_eq!(repr(&c, &deep_cache), "OrderedDict({15: 5})");
    // Repeated and cyclic references stay shared in a deep copy.
    let inner = list_of(vec![Value::int(1)]);
    let outer = list::new(vec![inner.clone(), inner]);
    list::append(&outer, Value::Shared(outer.object())).unwrap();
    let copied = copy::deep(&c, &Value::Shared(outer.object())).unwrap();
    let items = list::items(&list::of(&copied).unwrap()).unwrap();
    assert!(same(&items[0], &items[1]) && same(&items[2], &copied));
    list::clear(&outer).unwrap();
    list::clear(&list::of(&copied).unwrap()).unwrap();
}

// A fake runtime: candidates are locked vectors, enough to check the
// publication protocol (A2.3) without Python.
#[derive(Debug, Default)]
pub struct FakeList(Mutex<Vec<Value>>);
impl list::HostList for FakeList {
    fn len(&self) -> crate::Result<usize> {
        Ok(self.0.lock().unwrap().len())
    }
    fn get_item(&self, i: i64) -> crate::Result<Value> {
        Ok(self.0.lock().unwrap()[i as usize].clone())
    }
    fn set_item(&self, i: i64, v: Value) -> crate::Result<()> {
        self.0.lock().unwrap()[i as usize] = v;
        Ok(())
    }
    fn append(&self, v: Value) -> crate::Result<()> {
        self.0.lock().unwrap().push(v);
        Ok(())
    }
    fn insert(&self, i: i64, v: Value) -> crate::Result<()> {
        self.0.lock().unwrap().insert(i as usize, v);
        Ok(())
    }
    fn pop(&self, i: i64) -> crate::Result<Value> {
        Ok(self.0.lock().unwrap().remove(i as usize))
    }
    fn remove(&self, _: &Value) -> crate::Result<()> {
        unimplemented!()
    }
    fn clear(&self) -> crate::Result<()> {
        self.0.lock().unwrap().clear();
        Ok(())
    }
    fn items(&self) -> crate::Result<Vec<Value>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn repr(&self) -> crate::Result<String> {
        Ok("<fake list>".into())
    }
    fn iterator(&self) -> crate::Result<Value> {
        unimplemented!()
    }
    fn object(&self) -> crate::Result<Value> {
        Ok(Value::Foreign(Arc::new(self as *const Self as usize)))
    }
}
#[derive(Debug, Default)]
pub struct FakeMap(Mutex<Vec<(Value, Value)>>);
impl dict::HostMap for FakeMap {
    fn len(&self) -> crate::Result<usize> {
        Ok(self.0.lock().unwrap().len())
    }
    fn get_item(&self, k: &Value) -> crate::Result<Value> {
        let items = self.0.lock().unwrap();
        let found = items.iter().find(|(x, _)| key::equal(x, k));
        found
            .map(|(_, v)| v.clone())
            .ok_or_else(|| super::key_error(k))
    }
    fn contains(&self, k: &Value) -> crate::Result<bool> {
        Ok(self.0.lock().unwrap().iter().any(|(x, _)| key::equal(x, k)))
    }
    fn set_item(&self, k: Value, v: Value) -> crate::Result<()> {
        self.0.lock().unwrap().push((k, v));
        Ok(())
    }
    fn del_item(&self, _: &Value) -> crate::Result<()> {
        unimplemented!()
    }
    fn get(&self, k: &Value, d: Value) -> crate::Result<Value> {
        Ok(self.get_item(k).unwrap_or(d))
    }
    fn pop(&self, _: &Value, _: Option<Value>) -> crate::Result<Value> {
        unimplemented!()
    }
    fn popitem(&self, _: bool) -> crate::Result<(Value, Value)> {
        unimplemented!()
    }
    fn move_to_end(&self, _: &Value, _: bool) -> crate::Result<()> {
        unimplemented!()
    }
    fn clear(&self) -> crate::Result<()> {
        self.0.lock().unwrap().clear();
        Ok(())
    }
    fn items(&self) -> crate::Result<Vec<(Value, Value)>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn repr(&self) -> crate::Result<String> {
        Ok("<fake dict>".into())
    }
    fn iterator(&self, _: &str) -> crate::Result<Value> {
        unimplemented!()
    }
    fn object(&self) -> crate::Result<Value> {
        Ok(Value::Foreign(Arc::new(self as *const Self as usize)))
    }
}
pub struct FakeBuilder;
impl export::Builder for FakeBuilder {
    fn list(&mut self) -> crate::Result<Arc<dyn list::HostList>> {
        Ok(Arc::new(FakeList::default()))
    }
    fn dict(&mut self, _: dict::Flavor) -> crate::Result<Arc<dyn dict::HostMap>> {
        Ok(Arc::new(FakeMap::default()))
    }
    fn publish(&mut self, _: &crate::shared::SharedObject, _: &Value) {}
}
pub struct FakeRuntime;
impl Host for FakeRuntime {
    fn exports_containers(&self) -> bool {
        true
    }
    fn container_builder(&self) -> crate::Result<Box<dyn export::Builder + '_>> {
        Ok(Box::new(FakeBuilder))
    }
}

fn foreign_id(v: &Value) -> usize {
    match v {
        Value::Foreign(f) => *f.downcast_ref::<usize>().unwrap(),
        _ => panic!("not a candidate"),
    }
}

fn set_hook(hook: Option<Box<dyn FnMut()>>) {
    export::BEFORE_COMMIT.with(|h| *h.borrow_mut() = hook);
}

#[test]
fn publication_keeps_a_value_replacement_made_before_commit() {
    // A8 row 26: replace a value between snapshot and commit.
    let c = Ctx::new(bela_core::Context::global(), &FakeRuntime);
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, Value::str("k"), Value::str("old")).unwrap();
    let target = d.clone();
    let mut fired = false;
    set_hook(Some(Box::new(move || {
        if !fired {
            fired = true;
            dict::set_item(&ctx(), &target, Value::str("k"), Value::str("new")).unwrap();
        }
    })));
    export::export(&c, &Value::Shared(d.object())).unwrap();
    set_hook(None);
    let host = dict::host(&d).unwrap().expect("hosted");
    let items = host.items().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].1.py_repr().unwrap(), "'new'");
}

#[test]
fn publication_is_atomic_across_a_cyclic_component() {
    // A8 row 36: D <-> L, D changes after L's candidate was built.
    let c = Ctx::new(bela_core::Context::global(), &FakeRuntime);
    let d = dict::new(dict::Flavor::Dict);
    let l = list::new(vec![Value::Shared(d.object())]);
    dict::set_item(&c, &d, Value::str("l"), Value::Shared(l.object())).unwrap();
    let target = d.clone();
    let mut fired = false;
    set_hook(Some(Box::new(move || {
        if !fired {
            fired = true;
            dict::set_item(&ctx(), &target, Value::str("x"), Value::int(1)).unwrap();
        }
    })));
    let root = export::export(&c, &Value::Shared(d.object())).unwrap();
    set_hook(None);
    let dh = dict::host(&d).unwrap().unwrap();
    let lh = list::host(&l).unwrap().unwrap();
    // The published list points at the published dict, not a lost candidate.
    assert_eq!(foreign_id(&root), foreign_id(&dh.object().unwrap()));
    assert_eq!(
        foreign_id(&lh.items().unwrap()[0]),
        foreign_id(&dh.object().unwrap())
    );
    assert_eq!(dh.items().unwrap().len(), 2);
    // Hosted now: no reversal, operations go to the host store.
    assert_eq!(dict::len(&c, &d).unwrap(), 2);
    dh.clear().unwrap();
    lh.clear().unwrap();
}

#[test]
fn a_runtime_only_operand_exports_first() {
    // A2.4: a non-whitelisted key on a native dict under a runtime exports
    // the dict, then runs the one operation on the runtime's dict.
    let c = Ctx::new(bela_core::Context::global(), &FakeRuntime);
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, Value::int(1), Value::int(2)).unwrap();
    assert!(dict::host(&d).unwrap().is_none());
    let fifteen = Value::Expr(bela_core::Context::global().integer(bela_core::Integer::from(15)));
    assert!(!dict::contains(&c, &d, &fifteen).unwrap());
    let host = dict::host(&d).unwrap().expect("exported");
    assert_eq!(host.len().unwrap(), 1);
}

#[test]
fn a_natively_created_unsafe_key_blocks_export() {
    // Checkpoint C review §4 / G12: a C-created dict with an expression key
    // is published only when the runtime proves the key hashes natively;
    // this runtime cannot, so nothing is published and it stays Native.
    let d = dict::new(dict::Flavor::Dict);
    let fifteen = Value::Expr(bela_core::Context::global().integer(bela_core::Integer::from(15)));
    dict::set_item(&ctx(), &d, fifteen, Value::int(5)).unwrap();
    let c = Ctx::new(bela_core::Context::global(), &FakeRuntime);
    let err = export::export(&c, &Value::Shared(d.object()))
        .err()
        .unwrap();
    assert!(matches!(err, NativeError::Core(Error::Type(ref m)) if m.starts_with("cannot export")));
    assert!(dict::host(&d).unwrap().is_none());
}

#[test]
fn concurrent_exports_publish_one_canonical_object() {
    // A8 row 27: two threads export the same component.
    let d = dict::new(dict::Flavor::Dict);
    let l = list::new(vec![Value::int(1)]);
    dict::set_item(&ctx(), &d, Value::str("l"), Value::Shared(l.object())).unwrap();
    let roots: Vec<usize> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let d = d.clone();
                s.spawn(move || {
                    let c = Ctx::new(bela_core::Context::global(), &FakeRuntime);
                    foreign_id(&export::export(&c, &Value::Shared(d.object())).unwrap())
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let dh = dict::host(&d).unwrap().unwrap();
    assert!(
        roots
            .iter()
            .all(|r| *r == foreign_id(&dh.object().unwrap()))
    );
    let lh = list::host(&l).unwrap().unwrap();
    assert_eq!(
        foreign_id(&dh.items().unwrap()[0].1),
        foreign_id(&lh.object().unwrap())
    );
}

#[test]
fn rejection_never_renders_a_key_under_the_lock() {
    // Code review §1: a key whose repr re-enters the dict must not deadlock.
    let d = dict::new(dict::Flavor::Dict);
    let tuple = crate::physics_data::new(Value::Tuple(vec![Value::Shared(d.object())])).unwrap();
    dict::set_item(&ctx(), &d, Value::Shared(tuple.object()), Value::None).unwrap();
    let c = Ctx::new(bela_core::Context::global(), &FakeRuntime);
    let err = export::export(&c, &Value::Shared(d.object()))
        .err()
        .unwrap();
    assert!(
        matches!(err, NativeError::Core(Error::Type(ref m)) if m == "cannot export a natively created dict with a 'PhysicsTuple' key")
    );
    dict::clear(&ctx(), &d).unwrap();
}

#[test]
fn snapshot_carriers_are_normalized_and_traversed() {
    // Code review §3: a tuple holding a snapshot list holding an engine list.
    let c = ctx();
    let l = list::new(vec![]);
    let t = Value::Tuple(vec![Value::List(vec![Value::Shared(l.object())])]);
    let t = copy::adopt_snapshot(&c, t).unwrap();
    let Value::Tuple(items) = t.clone() else {
        panic!("tuple")
    };
    assert!(list::of(&items[0]).is_some());
    list::append(&l, t).unwrap();
    // Export reaches every node through the carrier: one transaction.
    let rt = Ctx::new(bela_core::Context::global(), &FakeRuntime);
    export::export(&rt, &Value::Shared(l.object())).unwrap();
    let inner = list::of(&items[0]).unwrap();
    assert!(list::host(&l).unwrap().is_some() && list::host(&inner).unwrap().is_some());
    list::host(&l).unwrap().unwrap().clear().unwrap();
}

#[test]
fn deepcopy_memoizes_the_instance_dict_in_either_order() {
    // Code review §4: [fc, vars(fc)] and [vars(fc), fc].
    let c = ctx();
    let fc = factor_cache(&c, Value::None);
    let vars = Value::Shared(
        instance::dict(&instance::of(&fc).unwrap())
            .unwrap()
            .object(),
    );
    for pair in [
        vec![fc.clone(), vars.clone()],
        vec![vars.clone(), fc.clone()],
    ] {
        let first_is_instance = instance::of(&pair[0]).is_some();
        let copied = copy::deep(&c, &list_of(pair)).unwrap();
        let items = list::items(&list::of(&copied).unwrap()).unwrap();
        let (obj, d) = if first_is_instance {
            (&items[0], &items[1])
        } else {
            (&items[1], &items[0])
        };
        let own = Value::Shared(
            instance::dict(&instance::of(obj).unwrap())
                .unwrap()
                .object(),
        );
        assert!(same(&own, d));
        assert!(!same(&own, &vars));
    }
}

#[test]
fn none_and_bytes_keys_hash_natively() {
    // Code review §5.
    let c = ctx();
    let d = dict::new(dict::Flavor::Dict);
    let raw = |b: &[u8]| Value::Bytes(b.into());
    dict::set_item(&c, &d, Value::None, Value::int(1)).unwrap();
    dict::set_item(&c, &d, raw(b"\xff\x00"), Value::int(2)).unwrap();
    dict::set_item(&c, &d, raw(b""), Value::int(3)).unwrap();
    dict::set_item(
        &c,
        &d,
        Value::Tuple(vec![Value::None, raw(b"a")]),
        Value::int(4),
    )
    .unwrap();
    assert_eq!(
        dict::get_item(&c, &d, &raw(b"\xff\x00"))
            .unwrap()
            .py_repr()
            .unwrap(),
        "2"
    );
    assert_eq!(
        dict::get_item(&c, &d, &Value::None)
            .unwrap()
            .py_repr()
            .unwrap(),
        "1"
    );
    assert!(dict::contains(&c, &d, &Value::Tuple(vec![Value::None, raw(b"a")])).unwrap());
    assert_eq!(dict::len(&c, &d).unwrap(), 4);
}

#[test]
fn native_attribute_semantics_for_methods_and_property_deletion() {
    let c = ctx();
    let fc = factor_cache(&c, Value::None);
    // A method is a bound-method value (the recipe's bound-method gate).
    let method = attr::get(&c, &fc, "get").unwrap();
    assert!(crate::object::callable::of(&method).is_some());
    let err = attr::del(&c, &fc, "maxsize").err().unwrap();
    assert!(
        matches!(err, NativeError::Core(Error::Attribute(ref m)) if m == "property 'maxsize' of 'FactorCache' object has no deleter")
    );
}

/// Drive a native iterator after one `next`, applying `mutate` in between;
/// returns what CPython's probe prints (items, `stop`, or the error text).
pub fn iterate_after(c: &Ctx<'_>, container: &Value, mutate: impl FnOnce()) -> Vec<String> {
    let it = crate::object::iter::of(c, container).unwrap();
    let Value::Iter(cell) = &it else {
        panic!("iterator")
    };
    let next = || (cell.lock().unwrap())();
    let mut out = vec![next().unwrap().unwrap().py_repr().unwrap()];
    mutate();
    for _ in 0..8 {
        match next() {
            Ok(Some(v)) => out.push(v.py_repr().unwrap()),
            Ok(None) => {
                out.push("stop".into());
                break;
            }
            Err(e) => {
                out.push(crate::error_message(&e));
                if out.len() > 6 {
                    break;
                }
            }
        }
    }
    out.truncate(4);
    out
}

pub fn dict_from(c: &Ctx<'_>, flavor: dict::Flavor, keys: &[Value]) -> dict::State {
    let d = dict::new(flavor);
    for k in keys {
        dict::set_item(c, &d, k.clone(), Value::None).unwrap();
    }
    d
}

#[test]
fn dict_iteration_follows_cpythons_algorithm() {
    // Expected outputs are CPython 3.14's (row 24).
    let c = ctx();
    let ints = |xs: &[i64]| xs.iter().map(|&x| Value::int(x)).collect::<Vec<_>>();
    let run = |keys: &[i64], f: &dyn Fn(&dict::State)| {
        let d = dict_from(&c, dict::Flavor::Dict, &ints(keys));
        let handle = Value::Shared(d.object());
        iterate_after(&c, &handle, || f(&d))
    };
    let del = |d: &dict::State, k: i64| dict::del_item(&ctx(), d, &Value::int(k)).unwrap();
    let add =
        |d: &dict::State, k: i64| dict::set_item(&ctx(), d, Value::int(k), Value::None).unwrap();
    assert_eq!(
        run(&[1, 2], &|d| {
            del(d, 2);
            add(d, 3)
        }),
        ["1", "3", "stop"]
    );
    assert_eq!(
        run(&[1, 2], &|d| {
            del(d, 1);
            add(d, 3)
        }),
        ["1", "2", "dictionary keys changed during iteration", "stop"]
    );
    let sized = run(&[1, 2], &|d| add(d, 3));
    assert_eq!(sized[1], "dictionary changed size during iteration");
    assert_eq!(sized[2], "dictionary changed size during iteration");
    assert_eq!(
        run(&[1, 2], &|d| dict::set_item(
            &ctx(),
            d,
            Value::int(2),
            Value::int(5)
        )
        .unwrap()),
        ["1", "2", "stop"]
    );
    assert_eq!(
        run(&[1, 2, 3, 4, 5], &|d| {
            del(d, 5);
            add(d, 6)
        }),
        ["1", "2", "3", "4"]
    );
}

#[test]
fn ordered_dict_and_list_iteration() {
    let c = ctx();
    let keys: Vec<_> = ["a", "b", "c"].iter().map(|k| Value::str(k)).collect();
    let run = |f: &dyn Fn(&dict::State)| {
        let d = dict_from(&c, dict::Flavor::OrderedDict, &keys);
        let handle = Value::Shared(d.object());
        iterate_after(&c, &handle, || f(&d))
    };
    let mte = |d: &dict::State, k: &str, last: bool| {
        dict::move_to_end(&ctx(), d, &Value::str(k), last).unwrap()
    };
    assert_eq!(
        run(&|d| mte(d, "b", true)),
        ["'a'", "OrderedDict mutated during iteration", "stop"]
    );
    assert_eq!(run(&|d| mte(d, "c", true)), ["'a'", "'b'", "'c'", "stop"]);
    assert_eq!(run(&|d| mte(d, "a", false)), ["'a'", "'b'", "'c'", "stop"]);
    let l = list::new(vec![Value::int(1), Value::int(2), Value::int(3)]);
    let handle = Value::Shared(l.object());
    let out = iterate_after(&c, &handle, || list::append(&l, Value::int(4)).unwrap());
    assert_eq!(out, ["1", "2", "3", "4"]);
}

#[test]
fn dict_views_are_live() {
    let c = ctx();
    let d = dict_from(&c, dict::Flavor::Dict, &[Value::int(1)]);
    let keys = attr::call(&c, &Value::Shared(d.object()), "keys", vec![]).unwrap();
    let items = attr::call(&c, &Value::Shared(d.object()), "items", vec![]).unwrap();
    dict::set_item(&c, &d, Value::int(2), Value::int(5)).unwrap();
    assert_eq!(repr(&c, &keys), "dict_keys([1, 2])");
    assert_eq!(repr(&c, &items), "dict_items([(1, None), (2, 5)])");
    assert_eq!(slot::len(&c, &keys).unwrap(), 2);
    assert!(
        slot::contains(
            &c,
            &items,
            &Value::Tuple(vec![Value::int(2), Value::int(5)])
        )
        .unwrap()
    );
    let od = dict_from(&c, dict::Flavor::OrderedDict, &[Value::str("a")]);
    let values = attr::call(&c, &Value::Shared(od.object()), "values", vec![]).unwrap();
    assert_eq!(repr(&c, &values), "odict_values([None])");
}

#[test]
fn ordinary_container_copies_index_and_iterator_fallback() {
    let c = ctx();
    let child = list_of(vec![Value::int(1)]);
    let source = list_of(vec![child.clone(), Value::str("x"), Value::str("x")]);
    let copied = attr::call(&c, &source, "copy", vec![]).unwrap();
    assert!(!same(&source, &copied));
    assert!(same(
        &child,
        &slot::get_item(&c, &copied, &Value::int(0)).unwrap()
    ));
    let index = attr::call(&c, &source, "index", vec![Value::str("x"), Value::int(-1)]).unwrap();
    assert_eq!(repr(&c, &index), "2");
    let missing = attr::call(&c, &source, "index", vec![Value::str("z")]).unwrap_err();
    assert!(
        matches!(missing, NativeError::Core(Error::InvalidArgument(ref s)) if s == "list.index(x): x not in list")
    );
    let d = Value::Shared(dict::new(dict::Flavor::Dict).object());
    slot::set_item(&c, &d, Value::str("a"), child.clone()).unwrap();
    let dc = attr::call(&c, &d, "copy", vec![]).unwrap();
    assert!(!same(&d, &dc));
    assert!(same(
        &child,
        &slot::get_item(&c, &dc, &Value::str("a")).unwrap()
    ));
    let tuple = Value::Tuple(vec![Value::int(2)]);
    let it = super::iter::of(&c, &tuple).unwrap();
    assert_eq!(repr(&c, &c.host.next_object(&it).unwrap().unwrap()), "2");
    assert!(c.host.next_object(&it).unwrap().is_none());
}

#[test]
fn static_method_invocation_omits_receiver() {
    static METHOD: crate::Op = crate::Op::method(
        "StaticTests.identity",
        "tests.StaticTests.identity",
        "StaticTests",
        &[crate::op::pos("value", crate::op::Ty::Any)],
        crate::op::Ty::Any,
        |_, a| Ok(a.value(0)),
    )
    .staticmethod();
    let c = ctx();
    let input = list_of(vec![Value::int(2), Value::int(3)]);
    let result = attr::invoke(&c, &METHOD, Value::None, vec![input.clone()]).unwrap();
    assert!(same(&input, &result));
}

#[test]
fn deferred_call_retains_lookup_before_arguments_mutate_the_method() {
    struct Echo;
    impl Host for Echo {
        fn call_object(&self, function: &Value, _: Vec<Value>) -> crate::Result<Value> {
            Ok(function.clone())
        }
    }
    static SPEC: class::ClassSpec = class::ClassSpec {
        key: "tests.Deferred",
        name: "Deferred",
        module: "tests",
        properties: &[],
        methods: &[],
    };
    let c = Ctx::new(bela_core::Context::global(), &Echo);
    let obj = Value::Shared(instance::new(&SPEC, SPEC.identity()).object());
    attr::set(&c, &obj, "method", Value::int(1)).unwrap();
    let result = attr::call_lazy(&c, &obj, "method", || {
        attr::set(&c, &obj, "method", Value::int(2))?;
        Ok(vec![])
    })
    .unwrap();
    assert_eq!(repr(&c, &result), "1");
    assert_eq!(repr(&c, &attr::get(&c, &obj, "method").unwrap()), "2");
    assert!(!attr::has(&c, &obj, "missing").unwrap());
}

#[test]
fn native_function_handles_have_a_call_attribute() {
    let c = ctx();
    let function = Value::Function(crate::function_classes::known("sin").unwrap());
    assert!(attr::has(&c, &function, "__call__").unwrap());
    assert!(!attr::has(&c, &Value::int(2), "__call__").unwrap());
}

#[test]
fn native_repr_uses_class_slot_not_instance_dictionary() {
    static METHOD: crate::Op = crate::Op::method(
        "ReprTests.__repr__",
        "tests.ReprTests.__repr__",
        "ReprTests",
        &[crate::op::pos("self", crate::op::Ty::Any)],
        crate::op::Ty::Any,
        |_, _| Ok(Value::str("class repr")),
    );
    static SPEC: class::ClassSpec = class::ClassSpec {
        key: "tests.ReprTests",
        name: "ReprTests",
        module: "tests",
        properties: &[],
        methods: &[&METHOD],
    };
    let c = ctx();
    let obj = Value::Shared(instance::new(&SPEC, SPEC.identity()).object());
    attr::set(&c, &obj, "__repr__", Value::str("instance override")).unwrap();
    assert_eq!(repr(&c, &obj), "class repr");
}

#[test]
fn native_module_binding_constructs_registered_classes_only() {
    let c = ctx();
    let obj = c
        .host
        .call_function(
            "sympy_bela.ntheory.factor_",
            "FactorCache",
            vec![],
            vec![("maxsize".into(), Value::int(2))],
        )
        .unwrap();
    assert!(instance::of(&obj).is_some());
    assert_eq!(repr(&c, &attr::get(&c, &obj, "maxsize").unwrap()), "2");
    assert!(
        c.host
            .call_function("sympy_bela.core", "sin", vec![Value::int(0)], vec![])
            .is_err()
    );
}

#[test]
fn native_method_calls_bind_keywords_without_positionalizing_hooks() {
    static METHOD: crate::Op = crate::Op::method(
        "KeywordTests.method",
        "tests.KeywordTests.method",
        "KeywordTests",
        &[
            crate::op::pos("self", crate::op::Ty::Any),
            crate::op::pos("first", crate::op::Ty::Any),
            crate::op::opt("second", crate::op::Ty::Any, crate::op::Lit::None),
        ],
        crate::op::Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(1), a.value(2)])),
    );
    static STATIC: crate::Op = crate::Op::method(
        "KeywordTests.static_call",
        "tests.KeywordTests.static_call",
        "KeywordTests",
        &[crate::op::pos("value", crate::op::Ty::Any)],
        crate::op::Ty::Any,
        |_, a| Ok(a.value(0)),
    )
    .staticmethod();
    static SPEC: class::ClassSpec = class::ClassSpec {
        key: "tests.KeywordTests",
        name: "KeywordTests",
        module: "tests",
        properties: &[],
        methods: &[&METHOD, &STATIC],
    };
    let c = ctx();
    let obj = Value::Shared(instance::new(&SPEC, SPEC.identity()).object());
    let result = attr::call_kw(
        &c,
        &obj,
        "method",
        vec![Value::int(1)],
        vec![("second".into(), Value::int(2))],
    )
    .unwrap();
    assert_eq!(repr(&c, &result), "(1, 2)");
    let static_result = attr::call_kw(
        &c,
        &obj,
        "static_call",
        vec![],
        vec![("value".into(), Value::int(3))],
    )
    .unwrap();
    assert_eq!(repr(&c, &static_result), "3");
    assert!(
        attr::call_kw(
            &c,
            &obj,
            "method",
            vec![Value::int(1)],
            vec![("first".into(), Value::int(2))]
        )
        .is_err()
    );
}

#[test]
fn native_instance_equality_is_used_by_container_elements_and_disables_hashing() {
    static EQ: crate::Op = crate::Op::method(
        "ElementEq.__eq__",
        "tests.ElementEq.__eq__",
        "ElementEq",
        &[
            crate::op::pos("self", crate::op::Ty::Any),
            crate::op::pos("other", crate::op::Ty::Any),
        ],
        crate::op::Ty::Any,
        |_, _| Ok(Value::Bool(true)),
    );
    static SPEC: class::ClassSpec = class::ClassSpec {
        key: "tests.ElementEq",
        name: "ElementEq",
        module: "tests",
        properties: &[],
        methods: &[&EQ],
    };
    let c = ctx();
    let a = Value::Shared(instance::new(&SPEC, SPEC.identity()).object());
    let b = Value::Shared(instance::new(&SPEC, SPEC.identity()).object());
    assert!(super::compare::equal(&c, &a, &b).unwrap());
    assert!(key::hash(&a).is_err());
    let a = list_of(vec![a]);
    let b = list_of(vec![b]);
    assert!(super::compare::equal(&c, &a, &b).unwrap());
}

#[test]
fn implicit_equality_ignores_instance_dunder_and_preserves_raw_results() {
    static EQ: crate::Op = crate::Op::method(
        "RawEq.__eq__",
        "tests.RawEq.__eq__",
        "RawEq",
        &[
            crate::op::pos("self", crate::op::Ty::Any),
            crate::op::pos("other", crate::op::Ty::Any),
        ],
        crate::op::Ty::Any,
        |_, _| Ok(Value::Bool(false)),
    );
    static SPEC: class::ClassSpec = class::ClassSpec {
        key: "tests.RawEq",
        name: "RawEq",
        module: "tests",
        properties: &[],
        methods: &[&EQ],
    };
    let c = ctx();
    let a = Value::Shared(instance::new(&SPEC, SPEC.identity()).object());
    attr::set(&c, &a, "__eq__", Value::None).unwrap();
    assert!(matches!(
        super::compare::rich_equal(&c, &a, &a).unwrap(),
        Value::Bool(false)
    ));
    // Containers separately optimize identical elements, as CPython does.
    assert!(super::compare::equal(&c, &a, &a).unwrap());
}

#[test]
fn implicit_instance_dict_is_live_and_not_shadowed_by_its_own_entries() {
    let c = ctx();
    let value = factor_cache(&c, Value::None);
    let fields = attr::get(&c, &value, "__dict__").unwrap();
    let expected = instance::dict(&instance::of(&value).unwrap()).unwrap();
    assert!(same(&fields, &Value::Shared(expected.object())));
    dict::set_item(&c, &expected, Value::str("__dict__"), Value::None).unwrap();
    assert!(same(&attr::get(&c, &value, "__dict__").unwrap(), &fields));
    attr::set(&c, &value, "caller_field", Value::int(17)).unwrap();
    assert!(crate::native_eq(
        &dict::get_item(&c, &expected, &Value::str("caller_field")).unwrap(),
        &Value::int(17)
    ));
    let slots = class::spec("sympy.polys.domains.domainelement.DomainElement").unwrap();
    let slotted = Value::Shared(instance::new(slots, slots.identity()).object());
    assert!(matches!(
        attr::get(&c, &slotted, "__dict__"),
        Err(NativeError::Core(Error::Attribute(_)))
    ));
}

#[test]
fn deferred_inherited_builtin_calls_keep_the_resolved_descriptor() {
    let c = ctx();
    for (key, method, arguments) in [
        (
            "sympy.series.gruntz.SubsSet",
            "get",
            vec![Value::str("missing"), Value::int(7)],
        ),
        ("sympy.core.cache._cache", "append", vec![Value::int(7)]),
    ] {
        let spec = class::spec(key).unwrap();
        let object = Value::Shared(instance::new(spec, spec.identity()).object());
        let result = attr::call_lazy(&c, &object, method, || {
            // Argument evaluation shadows the method. The descriptor selected
            // beforehand must still be the builtin, not this non-callable.
            attr::set(&c, &object, method, Value::int(99))?;
            Ok(arguments)
        })
        .unwrap();
        if method == "get" {
            assert_eq!(repr(&c, &result), "7");
        } else {
            assert!(matches!(result, Value::None));
            assert_eq!(
                repr(
                    &c,
                    &super::slot::get_item(&c, &object, &Value::int(0)).unwrap()
                ),
                "7"
            );
        }
        assert_eq!(repr(&c, &attr::get(&c, &object, method).unwrap()), "99");
        let mut evaluated = false;
        assert!(
            attr::call_lazy(&c, &object, "missing_builtin_method", || {
                evaluated = true;
                Ok(vec![])
            })
            .is_err()
        );
        assert!(!evaluated);
    }
}
