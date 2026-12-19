//! Object-K: native iterator kinds and generator frames (contract A3.4,
//! G7). Expected values are CPython 3.14's / SymPy 1.14's.
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::class_identity::Identity;
use crate::object::{attr, class, copy, dict, generator, iter, list, slot};
use crate::{NativeError, Value};

use super::tests::ctx;

fn message(e: &NativeError) -> String {
    crate::error_message(e)
}

fn next(it: &Value) -> Option<String> {
    let Value::Iter(cell) = it else {
        panic!("an iterator");
    };
    (cell.lock().unwrap())().unwrap().map(|v| show(&v))
}

fn show(v: &Value) -> String {
    v.py_repr().unwrap()
}

fn s(i: i64) -> String {
    i.to_string()
}

fn ints(values: &[i64]) -> Value {
    Value::Shared(list::new(values.iter().map(|&i| Value::int(i)).collect()).object())
}

#[test]
fn generators_refuse_copy_and_deepcopy() {
    // copy.copy(g) / copy.deepcopy(g): TypeError: cannot pickle 'generator' object.
    let c = ctx();
    let g = generator::generator(vec![Value::int(1)], |_, locals| Ok(locals.pop()));
    for e in [copy::shallow(&c, &g), copy::deep(&c, &g)] {
        let e = e.unwrap_err();
        assert!(matches!(e, NativeError::Core(bela_core::Error::Type(_))));
        assert_eq!(message(&e), "cannot pickle 'generator' object");
    }
    // An unregistered lazy sequence is a generator too.
    let lazy = Value::iter(|| Ok(None));
    assert_eq!(
        message(&copy::shallow(&c, &lazy).unwrap_err()),
        "cannot pickle 'generator' object"
    );
    // Inside a container being deep-copied, likewise.
    let holder = Value::Tuple(vec![Value::int(0), g]);
    assert_eq!(
        message(&copy::deep(&c, &holder).unwrap_err()),
        "cannot pickle 'generator' object"
    );
}

#[test]
fn list_iterators_copy_at_their_index() {
    // it = iter(l); next(it); copy.copy(it) continues on the same list at
    // index 1; copy.deepcopy(it) on a copy of the list.
    let c = ctx();
    let l = ints(&[10, 20, 30]);
    let it = iter::of(&c, &l).unwrap();
    assert_eq!(next(&it), Some(s(10)));
    let shallow = copy::shallow(&c, &it).unwrap();
    let deep = copy::deep(&c, &it).unwrap();
    list::append(&list::of(&l).unwrap(), Value::int(40)).unwrap();
    let drain = |it: &Value| std::iter::from_fn(|| next(it)).collect::<Vec<_>>();
    assert_eq!(drain(&shallow), vec![s(20), s(30), s(40)]);
    assert_eq!(drain(&deep), vec![s(20), s(30)]);
    // The original is not advanced by its copies.
    assert_eq!(next(&it), Some(s(20)));
    // An exhausted iterator copies to an exhausted iterator.
    drain(&it);
    assert_eq!(next(&copy::shallow(&c, &it).unwrap()), None);
    let Value::Iter(cell) = &it else { panic!() };
    assert!(matches!(
        generator::kind(cell),
        generator::Kind::List { list: None, .. }
    ));
}

#[test]
fn deep_copy_keeps_one_memo_for_an_iterator_and_its_list() {
    // copy.deepcopy((l, it)): the copied iterator runs over the copied list.
    let c = ctx();
    let l = ints(&[1, 2]);
    let it = iter::of(&c, &l).unwrap();
    let pair = copy::deep(&c, &Value::Tuple(vec![l, it])).unwrap();
    let Value::Tuple(items) = pair else { panic!() };
    list::append(&list::of(&items[0]).unwrap(), Value::int(3)).unwrap();
    let drained: Vec<_> = std::iter::from_fn(|| next(&items[1])).collect();
    assert_eq!(drained, vec![s(1), s(2), s(3)]);
}

#[test]
fn builtin_container_iterators_are_named_not_generators() {
    let c = ctx();
    let d = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let it = iter::of(&c, &d).unwrap();
    let Value::Iter(cell) = &it else { panic!() };
    assert!(matches!(
        generator::kind(cell),
        generator::Kind::Builtin("dict_keyiterator")
    ));
    let e = copy::shallow(&c, &it).unwrap_err();
    assert!(message(&e).contains("dict_keyiterator"), "{}", message(&e));
}

#[test]
fn a_generator_releases_its_frame_when_finished_or_failed() {
    let c = ctx();
    let owner: Value = Value::Foreign(Arc::new(7_u8));
    let Value::Foreign(object) = &owner else {
        panic!()
    };
    let weak = Arc::downgrade(object);
    let g = generator::generator(vec![owner.clone()], |_, locals| {
        Ok(if locals.len() == 1 {
            locals.push(Value::int(1));
            Some(Value::int(1))
        } else {
            None
        })
    });
    drop(owner);
    assert_eq!(next(&g), Some(s(1)));
    assert!(weak.upgrade().is_some(), "kept until finished");
    assert_eq!(next(&g), None);
    assert!(weak.upgrade().is_none(), "released at the end");
    assert_eq!(next(&g), None, "finished is sticky");

    let failing = generator::generator(vec![Value::int(0)], |_, _| {
        Err(bela_core::Error::Runtime("boom".into()).into())
    });
    assert!(failing_next(&failing).is_err());
    assert_eq!(next(&failing), None, "a failed generator is finished");
    let _ = c;
}

fn failing_next(it: &Value) -> crate::Result<Option<Value>> {
    let Value::Iter(cell) = it else { panic!() };
    (cell.lock().unwrap())()
}

fn edges(it: &Value) -> Vec<usize> {
    let Value::Iter(cell) = it else { panic!() };
    let mut seen = Vec::new();
    generator::gc_edges::<()>(cell, &mut |object| {
        seen.push(object as *const _ as *const () as usize);
        Ok(())
    })
    .unwrap();
    seen
}

// Even a private cell uses the process-wide generator registry. A parallel
// test can hold that lock while registering or dropping an unrelated iterator;
// the collector deliberately declines instead of blocking. Retry only the
// operations expected to make progress, with their exact assertions intact.
fn collector_progress(mut attempt: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !attempt() {
        assert!(Instant::now() < deadline, "collector made no progress");
        std::thread::yield_now();
    }
}

#[test]
fn collector_sees_only_sole_owned_frame_edges() {
    let owned = Arc::new(1_u32);
    let address = Arc::as_ptr(&owned) as *const () as usize;
    let g = generator::generator(vec![Value::Tuple(vec![Value::Foreign(owned)])], |_, _| {
        Ok(Some(Value::None))
    });
    collector_progress(|| {
        let observed = edges(&g);
        if observed.is_empty() {
            return false;
        }
        assert_eq!(observed, vec![address]);
        true
    });

    // A second owner of the cell (a native alias): nothing is reported.
    let alias = g.clone();
    assert!(edges(&g).is_empty());
    drop(alias);

    // A foreign value also held natively elsewhere: not reported.
    let shared: Arc<dyn std::any::Any + Send + Sync> = Arc::new(2_u32);
    let weak = Arc::downgrade(&shared);
    let held = Value::Foreign(shared.clone());
    let g2 = generator::generator(vec![held], |_, _| Ok(None));
    assert!(edges(&g2).is_empty());
    drop(shared);
    collector_progress(|| {
        let observed = edges(&g2);
        assert!(observed.len() <= 1);
        observed.len() == 1
    });

    // tp_clear finishes the generator and releases the frame.
    let Value::Iter(cell) = &g2 else { panic!() };
    collector_progress(|| {
        generator::gc_clear(cell);
        weak.strong_count() == 0
    });
    assert!(edges(&g2).is_empty());
    assert_eq!(next(&g2), None);

    // Non-generator iterators have no frame.
    let c = ctx();
    assert!(edges(&iter::of(&c, &ints(&[1])).unwrap()).is_empty());
}

#[test]
fn ind_pos_iterates_lazily_and_refuses_copy_natively() {
    // SymPy: it = iter(_IndPos(1, 2)); owner.arg = 3 before next -> 3, ...
    let c = ctx();
    let spec = class::spec("sympy.tensor.array.expressions.array_expressions._IndPos").unwrap();
    let owner =
        Identity::construct(&spec.identity(), &c, &[Value::int(1), Value::int(2)], &[]).unwrap();
    let it = slot::iter_instance(&c, &owner).unwrap();
    attr::set(&c, &owner, "arg", Value::int(3)).unwrap();
    assert_eq!(next(&it), Some(s(3)));
    attr::set(&c, &owner, "rel", Value::int(5)).unwrap();
    assert_eq!(
        next(&it),
        Some(s(2)),
        "the list was built at the first next()"
    );
    assert_eq!(next(&it), None);
    let fresh = slot::iter_instance(&c, &owner).unwrap();
    assert_eq!(
        message(&copy::shallow(&c, &fresh).unwrap_err()),
        "cannot pickle 'generator' object"
    );
    assert_eq!(
        show(&attr::call(&c, &owner, "__str__", vec![]).unwrap()),
        "'_IndPos(3, 5)'"
    );
    // The owner itself copies (a plain dict-layout instance).
    let copied = copy::deep(&c, &owner).unwrap();
    assert_eq!(show(&attr::get(&c, &copied, "rel").unwrap()), "5");
}
