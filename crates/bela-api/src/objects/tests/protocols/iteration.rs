//! iteration object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn native_iterators_share_cursor_preserve_none_and_validate_context() {
    let c = Context::new();
    let iterator = iter_value(&c, &Value::List(vec![Value::None, Value::Int(7)])).unwrap();
    let alias = method(&c, &iterator, "__iter__", &[], &[]).unwrap();
    assert!(matches!(
        next_value(&c, &iterator).unwrap(),
        Some(Value::None)
    ));
    assert!(matches!(
        next_value(&c, &alias).unwrap(),
        Some(Value::Int(7))
    ));
    assert!(next_value(&c, &iterator).unwrap().is_none());
    assert!(matches!(
        method(&c, &alias, "__next__", &[], &[]),
        Err(Error::StopIteration)
    ));
    let array = call(
        &c,
        "MutableDenseNDimArray",
        &[Value::List(vec![Value::Int(1), Value::Int(2)])],
        &[],
    )
    .unwrap();
    let iterator = iter_value(&c, &array).unwrap();
    method(
        &c,
        &array,
        "__setitem__",
        &[Value::Int(1), Value::Int(9)],
        &[],
    )
    .unwrap();
    assert!(matches!(
        next_value(&c, &iterator).unwrap(),
        Some(Value::Int(1))
    ));
    assert!(matches!(next_value(&c,&iterator).unwrap(),Some(Value::Expr(e)) if e==c.int(9)));
    let foreign = Context::new();
    let iterator = iter_value(
        &foreign,
        &Value::Tuple(vec![Value::Expr(foreign.symbol("x"))]),
    )
    .unwrap();
    assert!(matches!(
        next_value(&c, &iterator),
        Err(Error::ContextMismatch)
    ));
    assert!(next_value(&foreign, &iterator).unwrap().is_some());
}

#[test]
fn native_callable_checks_context_and_retains_owned_state() {
    #[derive(Debug)]
    struct Identity(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl NativeCallable for Identity {
        fn invoke(&self, _: &Context, args: &[Value], _: &[(String, Value)]) -> Result<Value> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(args[0].clone())
        }
    }
    let c = Context::new();
    let foreign = Context::new();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let callback = Value::callable(&c, Identity(calls.clone()));
    let alias = callback.clone();
    drop(callback);
    assert!(matches!(
        invoke(&c, &alias, &[Value::None], &[]).unwrap(),
        Value::None
    ));
    assert!(matches!(
        invoke(&foreign, &alias, &[Value::None], &[]),
        Err(Error::ContextMismatch)
    ));
    assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(matches!(
        method(&c, &alias, "__call__", &[Value::Int(7)], &[]).unwrap(),
        Value::Int(7)
    ));
}

#[test]
fn generator_send_close_share_startup_and_shutdown_through_frozen_aliases() {
    let c = Context::new();
    let generator = call(&c, "divisors", &[Value::Int(12), Value::Bool(true)], &[]).unwrap();
    let alias = generator.frozen().unwrap();
    let foreign = Context::new();
    assert!(matches!(
        method(&foreign, &alias, "close", &[], &[]),
        Err(Error::ContextMismatch)
    ));
    assert!(matches!(
        method(&c, &alias, "send", &[Value::Int(0)], &[]),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(&c, &generator, "send", &[Value::None], &[]).unwrap(),
        Value::Int(1)
    ));
    assert!(matches!(
        method(&c, &alias, "send", &[Value::Int(42)], &[]).unwrap(),
        Value::Int(2)
    ));
    assert!(matches!(
        method(&c, &alias, "close", &[], &[]).unwrap(),
        Value::None
    ));
    assert!(next_value(&c, &generator).unwrap().is_none());
    assert_eq!(
        method(&c, &generator, "send", &[Value::Int(42)], &[]).unwrap_err(),
        Error::StopIteration
    );
    assert!(matches!(
        method(&c, &generator, "close", &[], &[]).unwrap(),
        Value::None
    ));
}

#[test]
fn generator_close_before_start_does_not_run_deferred_validation() {
    let c = Context::new();
    let generator = call(&c, "primerange", &[Value::None], &[]).unwrap();
    method(&c, &generator, "close", &[], &[]).unwrap();
    assert!(next_value(&c, &generator).unwrap().is_none());
    let Value::Iterator(iterator) = generator else {
        unreachable!()
    };
    let state = iterator.lock().unwrap();
    assert!(state.done && state.number_stream.is_none() && matches!(state.source, Value::None));
}

#[test]
fn generator_shutdown_releases_callbacks_after_unlocking_retired_frame() {
    use std::sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
    };
    #[derive(Debug)]
    struct Observer {
        iterator: Weak<IteratorValue>,
        drops: Arc<AtomicUsize>,
    }
    impl NativeCallable for Observer {
        fn invoke(&self, _: &Context, _: &[Value], _: &[(String, Value)]) -> Result<Value> {
            Ok(Value::None)
        }
    }
    impl Drop for Observer {
        fn drop(&mut self) {
            let iterator = self.iterator.upgrade().unwrap();
            let state = iterator
                .state
                .try_lock()
                .expect("destructors may reenter the frame");
            assert!(state.done && matches!(state.source, Value::None));
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }
    for path in ["close", "exhaust", "error"] {
        let c = Context::new();
        let value = Value::iterator(Value::None, "generator", c.zero(), None);
        let Value::Iterator(iterator) = &value else {
            unreachable!()
        };
        let drops = Arc::new(AtomicUsize::new(0));
        let callback = Value::callable(
            &c,
            Observer {
                iterator: Arc::downgrade(iterator),
                drops: drops.clone(),
            },
        );
        if path == "error" {
            let source = call(&c, "MutableDenseNDimArray", &[], &[]).unwrap();
            let Value::Array(array) = &source else {
                unreachable!()
            };
            array.lock().unwrap().raw = Some(vec![callback]);
            iterator.lock().unwrap().source = source;
            assert!(next_value(&c, &value).is_err());
        } else {
            iterator.lock().unwrap().source = Value::List(vec![callback]);
            if path == "close" {
                method(&c, &value, "close", &[], &[]).unwrap();
            } else {
                drop(next_value(&c, &value).unwrap());
                assert_eq!(drops.load(Ordering::SeqCst), 0);
                assert!(next_value(&c, &value).unwrap().is_none());
            }
        }
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        method(&c, &value, "close", &[], &[]).unwrap();
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn shared_truth_handles_empty_native_classes_and_does_not_consume_iterators() {
    bela_matrix::install();
    bela_matrices::install();
    bela_sets::install();
    bela_tensor::install();
    let c = Context::new();
    for (name, args) in [
        ("Matrix", vec![Value::List(vec![])]),
        ("ImmutableDenseNDimArray", vec![Value::List(vec![])]),
        ("MutableDenseNDimArray", vec![]),
        ("Range", vec![Value::Int(0)]),
        ("FiniteSet", vec![]),
    ] {
        assert!(!truth::truth(&call(&c, name, &args, &[]).unwrap()).unwrap());
    }
    assert!(!truth::truth(&Value::Expr(c.tuple(&[]).unwrap())).unwrap());
    let iterator = iter_value(&c, &Value::List(vec![Value::Int(1)])).unwrap();
    assert!(truth::truth(&iterator).unwrap());
    assert!(matches!(
        next_value(&c, &iterator).unwrap(),
        Some(Value::Int(1))
    ));
    assert!(truth::truth(&iterator).unwrap());
    assert_eq!(
        truth::truth(&Value::NotImplemented).unwrap_err(),
        Error::Type("NotImplemented should not be used in a boolean context".into())
    );
}

#[test]
fn finite_set_iterators_share_cursors_and_preserve_symbolic_cells() {
    let c = Context::new();
    let set = call(
        &c,
        "FiniteSet",
        &[Value::Int(2), Value::Int(1), Value::Int(2)],
        &[],
    )
    .unwrap();
    let iterator = iter_value(&c, &set).unwrap();
    assert_eq!(iterator.type_name().unwrap(), "tuple_iterator");
    let alias = method(&c, &iterator, "__iter__", &[], &[]).unwrap();
    assert!(matches!(next_value(&c, &iterator).unwrap(), Some(Value::Expr(e)) if e == c.one()));
    assert!(matches!(next_value(&c, &alias).unwrap(), Some(Value::Expr(e)) if e == c.int(2)));
    assert!(next_value(&c, &iterator).unwrap().is_none());
    assert!(next_value(&c, &alias).unwrap().is_none());
    let empty = call(&c, "FiniteSet", &[], &[]).unwrap();
    let iterator = iter_value(&c, &empty).unwrap();
    assert_eq!(iterator.type_name().unwrap(), "list_iterator");
    assert!(next_value(&c, &iterator).unwrap().is_none());
    assert!(
        matches!(method(&c, &Value::Str(",".into()), "join", &[empty], &[]).unwrap(), Value::Str(s) if s.is_empty())
    );
}
