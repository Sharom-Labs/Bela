//! Regressions from the object-D code review
//! (D1–D10); expected values are
//! CPython 3.14's.
use std::sync::{Arc, Mutex};

use super::tests::{FakeMap, FakeRuntime, ctx, dict_from, iterate_after, repr};
use crate::object::{attr, copy, dict, export, instance, list};
use crate::{Ctx, Value};

/// D1: a view stored in its own dict prints `...`, from either root.
#[test]
fn recursive_views_print_an_ellipsis() {
    let c = ctx();
    let d = dict::new(dict::Flavor::Dict);
    let handle = Value::Shared(d.object());
    let values = attr::call(&c, &handle, "values", vec![]).unwrap();
    dict::set_item(&c, &d, Value::int(1), values.clone()).unwrap();
    assert_eq!(repr(&c, &values), "dict_values([...])");
    assert_eq!(repr(&c, &handle), "{1: dict_values([...])}");
    let e = dict::new(dict::Flavor::Dict);
    let items = attr::call(&c, &Value::Shared(e.object()), "items", vec![]).unwrap();
    dict::set_item(&c, &e, Value::int(1), items.clone()).unwrap();
    assert_eq!(repr(&c, &items), "dict_items([(1, ...)])");
    dict::clear(&c, &d).unwrap();
    dict::clear(&c, &e).unwrap();
}

/// D3: a Hosted container's method runs on the store's own runtime when
/// the caller (a native thread) has none.
#[derive(Debug, Default)]
struct Logged(FakeMap, Mutex<Vec<String>>);
impl dict::HostMap for Logged {
    fn len(&self) -> crate::Result<usize> {
        self.0.len()
    }
    fn get_item(&self, k: &Value) -> crate::Result<Value> {
        self.0.get_item(k)
    }
    fn contains(&self, k: &Value) -> crate::Result<bool> {
        self.0.contains(k)
    }
    fn set_item(&self, k: Value, v: Value) -> crate::Result<()> {
        self.0.set_item(k, v)
    }
    fn del_item(&self, k: &Value) -> crate::Result<()> {
        self.0.del_item(k)
    }
    fn get(&self, k: &Value, d: Value) -> crate::Result<Value> {
        self.0.get(k, d)
    }
    fn pop(&self, k: &Value, d: Option<Value>) -> crate::Result<Value> {
        self.0.pop(k, d)
    }
    fn popitem(&self, last: bool) -> crate::Result<(Value, Value)> {
        self.0.popitem(last)
    }
    fn move_to_end(&self, k: &Value, last: bool) -> crate::Result<()> {
        self.0.move_to_end(k, last)
    }
    fn clear(&self) -> crate::Result<()> {
        self.0.clear()
    }
    fn items(&self) -> crate::Result<Vec<(Value, Value)>> {
        self.0.items()
    }
    fn repr(&self) -> crate::Result<String> {
        self.0.repr()
    }
    fn iterator(&self, m: &str) -> crate::Result<Value> {
        self.0.iterator(m)
    }
    fn object(&self) -> crate::Result<Value> {
        self.0.object()
    }
    fn call(&self, method: &str, args: Vec<Value>) -> crate::Result<Value> {
        self.1
            .lock()
            .unwrap()
            .push(format!("{method}/{}", args.len()));
        Ok(Value::int(42))
    }
}

#[test]
fn hosted_container_methods_run_without_a_caller_runtime() {
    let c = ctx();
    let store = Arc::new(Logged::default());
    let d = dict::hosted(dict::Flavor::OrderedDict, store.clone());
    let handle = Value::Shared(d.object());
    let got = attr::call(&c, &handle, "move_to_end", vec![Value::int(3)]).unwrap();
    assert_eq!(got.py_repr().unwrap(), "42");
    assert_eq!(*store.1.lock().unwrap(), ["move_to_end/1"]);
}

/// D4: a native graph reaching a Python object is not deep-copied leaf by
/// leaf (each with its own runtime memo).
#[derive(Debug)]
struct View;
impl instance::HostView for View {
    fn object(&self) -> crate::Result<Value> {
        Ok(Value::Foreign(Arc::new(0usize)))
    }
    fn class(&self) -> crate::Result<crate::class_identity::Class> {
        unimplemented!()
    }
    fn get_attr(&self, _: &str) -> crate::Result<Value> {
        unimplemented!()
    }
    fn set_attr(&self, _: &str, _: Value) -> crate::Result<()> {
        unimplemented!()
    }
    fn del_attr(&self, _: &str) -> crate::Result<()> {
        unimplemented!()
    }
    fn call_method(&self, _: &str, _: Vec<Value>) -> crate::Result<Value> {
        unimplemented!()
    }
    fn get_item(&self, _: Value) -> crate::Result<Value> {
        unimplemented!()
    }
    fn set_item(&self, _: Value, _: Value) -> crate::Result<()> {
        unimplemented!()
    }
    fn del_item(&self, _: Value) -> crate::Result<()> {
        unimplemented!()
    }
    fn contains(&self, _: Value) -> crate::Result<bool> {
        unimplemented!()
    }
    fn len(&self) -> crate::Result<usize> {
        unimplemented!()
    }
    fn repr(&self) -> crate::Result<String> {
        unimplemented!()
    }
    fn copy(&self, _: bool) -> crate::Result<Value> {
        Ok(Value::str("whole runtime copy"))
    }
}

#[test]
fn mixed_deepcopy_is_refused_and_a_python_root_is_copied_whole() {
    let c = ctx();
    let spec = crate::object::class::spec("sympy.ntheory.factor_.FactorCache").unwrap();
    let a = Value::Shared(instance::hosted(spec, Arc::new(View)).object());
    let b = Value::Shared(instance::hosted(spec, Arc::new(View)).object());
    let root = Value::Shared(list::new(vec![a.clone(), b]).object());
    let err = copy::deep(&c, &root).err().unwrap();
    assert!(crate::error_message(&err).contains("inside a native graph"));
    assert_eq!(
        copy::deep(&c, &a).unwrap().py_repr().unwrap(),
        "'whole runtime copy'"
    );
}

/// D8: a list iterator continues on the exported list; a dict with a live
/// native iterator is not published, and is once the iterator is done.
#[test]
fn export_and_live_iterators() {
    let runtime = FakeRuntime;
    let c = Ctx::new(bela_core::Context::global(), &runtime);
    let l = list::new(vec![Value::int(1), Value::int(2)]);
    let lh = Value::Shared(l.object());
    let out = iterate_after(&c, &lh, || {
        export::export(&c, &lh).unwrap();
        list::append(&l, Value::int(3)).unwrap();
    });
    assert_eq!(out, ["1", "2", "3", "stop"]);
    let d = dict_from(&ctx(), dict::Flavor::Dict, &[Value::int(1)]);
    let dh = Value::Shared(d.object());
    let it = crate::object::iter::of(&c, &dh).unwrap();
    let err = export::export(&c, &dh).err().unwrap();
    assert!(crate::error_message(&err).contains("native iterator"));
    let Value::Iter(cell) = &it else {
        panic!("iterator")
    };
    while (cell.lock().unwrap())().unwrap().is_some() {}
    export::export(&c, &dh).unwrap();
}

/// D9 and D10: CPython's table transitions and OrderedDict's logical end.
#[test]
fn dict_layout_transitions_and_ordered_dict_end() {
    let c = ctx();
    // Consume both keys, popitem, insert: the tail position is reused.
    let d = dict_from(&c, dict::Flavor::Dict, &[Value::int(1), Value::int(2)]);
    let dh = Value::Shared(d.object());
    let it = crate::object::iter::of(&c, &dh).unwrap();
    let Value::Iter(cell) = &it else {
        panic!("iterator")
    };
    let next = || (cell.lock().unwrap())();
    assert_eq!(next().unwrap().unwrap().py_repr().unwrap(), "1");
    assert_eq!(next().unwrap().unwrap().py_repr().unwrap(), "2");
    dict::popitem(&c, &d, true).unwrap();
    dict::set_item(&c, &d, Value::int(3), Value::None).unwrap();
    assert!(next().unwrap().is_none());
    // A first non-string key compacts a string-keyed table.
    let keys = ["a", "b", "c"].map(Value::str);
    let s = dict_from(&c, dict::Flavor::Dict, &keys);
    let sh = Value::Shared(s.object());
    let out = iterate_after(&c, &sh, || {
        dict::del_item(&ctx(), &s, &Value::str("a")).unwrap();
        dict::set_item(&ctx(), &s, Value::int(4), Value::int(0)).unwrap();
    });
    assert_eq!(out, ["'a'", "'c'", "4", "stop"]);
    // OrderedDict: the end is checked before mutation.
    let od = dict_from(&c, dict::Flavor::OrderedDict, &[Value::str("a")]);
    let oh = Value::Shared(od.object());
    let out = iterate_after(&c, &oh, || {
        dict::set_item(&ctx(), &od, Value::str("b"), Value::int(2)).unwrap()
    });
    assert_eq!(out, ["'a'", "stop"]);
    let empty = dict::new(dict::Flavor::OrderedDict);
    let eh = Value::Shared(empty.object());
    let it = crate::object::iter::of(&c, &eh).unwrap();
    dict::set_item(&c, &empty, Value::str("x"), Value::int(1)).unwrap();
    let Value::Iter(cell) = &it else {
        panic!("iterator")
    };
    assert!((cell.lock().unwrap())().unwrap().is_none());
}

/// Object-E review §3: an iterator created between collection and commit
/// stops the publication (checked under the commit locks).
#[test]
fn a_live_iterator_made_before_commit_blocks_publication() {
    let runtime = FakeRuntime;
    let c = Ctx::new(bela_core::Context::global(), &runtime);
    let d = dict_from(&ctx(), dict::Flavor::Dict, &[Value::int(1)]);
    let dh = Value::Shared(d.object());
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = made.clone();
    let target = dh.clone();
    export::BEFORE_COMMIT.with(|h| {
        *h.borrow_mut() = Some(Box::new(move || {
            if slot.borrow().is_none() {
                *slot.borrow_mut() = Some(crate::object::iter::of(&ctx(), &target).unwrap());
            }
        }))
    });
    let result = export::export(&c, &dh);
    export::BEFORE_COMMIT.with(|h| *h.borrow_mut() = None);
    assert!(result.is_err());
    assert!(dict::host(&d).unwrap().is_none());
    // The iterator still works natively.
    let it = made.borrow_mut().take().unwrap();
    let Value::Iter(cell) = &it else {
        panic!("iterator")
    };
    assert_eq!(
        (cell.lock().unwrap())()
            .unwrap()
            .unwrap()
            .py_repr()
            .unwrap(),
        "1"
    );
}

/// Object-F review F8: a set update keeps the items read before an
/// iteration error, and an intersection stops once complete.
#[test]
fn set_operands_stream_in_source_order() {
    let c = ctx();
    let failing = || {
        let mut n = 0;
        Value::iter(move || {
            n += 1;
            match n {
                1 => Ok(Some(Value::int(1))),
                _ => Err(bela_core::Error::Runtime("boom".into()).into()),
            }
        })
    };
    let s = Value::Shared(
        crate::object::set::from_items(&c, crate::object::set::Flavor::Set, vec![])
            .unwrap()
            .object(),
    );
    assert!(attr::call(&c, &s, "update", vec![failing()]).is_err());
    assert_eq!(repr(&c, &s), "{1}");
    let one = Value::Shared(
        crate::object::set::from_items(&c, crate::object::set::Flavor::Set, vec![Value::int(1)])
            .unwrap()
            .object(),
    );
    let r = attr::call(&c, &one, "intersection", vec![failing()]).unwrap();
    assert_eq!(repr(&c, &r), "{1}");
}

/// Object-F review F9: a dict subclass compares as its items and is
/// unhashable.
#[test]
fn builtin_subclasses_compare_as_their_builtin() {
    let c = ctx();
    let spec = crate::object::class::spec("sympy.series.gruntz.SubsSet").unwrap();
    let make =
        || crate::class_identity::Identity::construct(&spec.identity(), &c, &[], &[]).unwrap();
    let (a, b) = (make(), make());
    crate::object::slot::set_item(&c, &a, Value::int(1), Value::int(2)).unwrap();
    crate::object::slot::set_item(&c, &b, Value::int(1), Value::int(2)).unwrap();
    assert!(crate::object::compare::equal(&c, &a, &b).unwrap());
    let d = dict_from(&c, dict::Flavor::Dict, &[]);
    dict::set_item(&c, &d, Value::int(1), Value::int(2)).unwrap();
    assert!(crate::object::compare::equal(&c, &a, &Value::Shared(d.object())).unwrap());
    assert!(
        crate::error_message(&crate::object::key::hash(&a).err().unwrap()).contains("unhashable")
    );
}
