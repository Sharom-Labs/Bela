//! matrices / mutation object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::matrices::*;

#[test]
fn matrix_update_callbacks_observe_live_state_and_keep_partial_writes() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    #[derive(Debug)]
    struct Update {
        matrix: Value,
        calls: Arc<AtomicUsize>,
        fail: Arc<AtomicBool>,
    }
    impl NativeCallable for Update {
        fn invoke(&self, c: &Context, args: &[Value], _: &[(String, Value)]) -> Result<Value> {
            let n = self.calls.fetch_add(1, Ordering::Relaxed);
            assert!(matches!(args[1], Value::Int(index) if index == n as i64));
            if self.fail.load(Ordering::Relaxed) && n == 1 {
                return Err(Error::InvalidArgument("second update failed".into()));
            }
            let head = method(
                c,
                &self.matrix,
                "__getitem__",
                &[Value::Tuple(vec![Value::Int(0), Value::Int(0)])],
                &[],
            )?;
            Ok(Value::expression(c.add_(vec![
                to_expr(c, &args[0])?.unwrap(),
                to_expr(c, &head)?.unwrap(),
            ])))
        }
    }
    let c = Context::new();
    let matrix = call(
        &c,
        "Matrix",
        &[Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]),
            Value::List(vec![Value::Int(4), Value::Int(5), Value::Int(6)]),
        ])],
        &[],
    )
    .unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let fail = Arc::new(AtomicBool::new(false));
    let callback = Value::callable(
        &c,
        Update {
            matrix: matrix.clone(),
            calls: calls.clone(),
            fail: fail.clone(),
        },
    );
    assert!(matches!(
        method(
            &c,
            &matrix,
            "row_op",
            &[Value::Int(0), callback.clone()],
            &[]
        )
        .unwrap(),
        Value::None
    ));
    let Value::Matrix(state) = &matrix else {
        panic!("matrix")
    };
    assert_eq!(
        state.snapshot().unwrap().data,
        [2, 4, 5, 4, 5, 6].map(|n| c.int(n))
    );
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    calls.store(0, Ordering::Relaxed);
    fail.store(true, Ordering::Relaxed);
    assert!(
        matches!(method(&c, &matrix, "col_op", &[Value::Int(0), callback], &[]),
        Err(Error::InvalidArgument(message)) if message == "second update failed")
    );
    assert_eq!(
        state.snapshot().unwrap().data,
        [4, 4, 5, 4, 5, 6].map(|n| c.int(n))
    );
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}

#[test]
fn invalid_matrix_indices_can_alias_the_receiver_without_locking_it_twice() {
    let c = Context::new();
    let matrix = call(
        &c,
        "Matrix",
        &[Value::List(vec![Value::Int(1), Value::Int(2)])],
        &[],
    )
    .unwrap();
    assert!(matches!(
        method(
            &c,
            &matrix,
            "row_swap",
            &[matrix.clone(), Value::Int(0)],
            &[]
        ),
        Err(Error::Index(_))
    ));
    assert!(matches!(
        method(
            &c,
            &matrix,
            "row_mult",
            &[matrix.clone(), Value::Int(2)],
            &[]
        ),
        Err(Error::Index(_))
    ));
}

#[test]
fn elementary_operations_normalize_ignored_factors_and_return_fresh_storage() {
    let c = Context::new();
    let matrix = call(
        &c,
        "Matrix",
        &[Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2)]),
            Value::List(vec![Value::Int(3), Value::Int(4)]),
        ])],
        &[],
    )
    .unwrap();
    let swapped = method(
        &c,
        &matrix,
        "elementary_row_op",
        &[
            Value::Str("n<->m".into()),
            Value::Int(0),
            Value::Expr(c.symbol("ignored")),
        ],
        &[("row1".into(), Value::Int(1))],
    )
    .unwrap();
    let Value::Matrix(result) = &swapped else {
        panic!("matrix result")
    };
    assert!(result.mutable);
    assert_eq!(
        result.snapshot().unwrap().data,
        [3, 4, 1, 2].map(|n| c.int(n))
    );
    method(&c, &swapped, "fill", &[Value::Int(9)], &[]).unwrap();
    let Value::Matrix(original) = &matrix else {
        panic!("matrix receiver")
    };
    assert_eq!(
        original.snapshot().unwrap().data,
        [1, 2, 3, 4].map(|n| c.int(n))
    );
    assert!(matches!(
        method(&c, &matrix, "elementary_row_op", &[], &[]),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn matrix_mapping_uses_backing_order_after_reinsertion() {
    use std::sync::{Arc, Mutex};
    #[derive(Debug)]
    struct Record(Arc<Mutex<Vec<crate::Expr>>>);
    impl NativeCallable for Record {
        fn invoke(&self, _: &Context, args: &[Value], _: &[(String, Value)]) -> Result<Value> {
            let Value::Expr(e) = &args[0] else {
                panic!("expected expression cell")
            };
            self.0.lock().unwrap().push(e.clone());
            Ok(args[0].clone())
        }
    }
    let c = Context::new();
    let m = call(
        &c,
        "Matrix",
        &[Value::List(vec![
            Value::List(vec![Value::Int(1), Value::Int(2)]),
            Value::List(vec![Value::Int(3), Value::Int(0)]),
        ])],
        &[],
    )
    .unwrap();
    let key = Value::Tuple(vec![Value::Int(0), Value::Int(0)]);
    for n in [0, 4] {
        method(&c, &m, "__setitem__", &[key.clone(), Value::Int(n)], &[]).unwrap();
    }
    let seen = Arc::new(Mutex::new(vec![]));
    let mapped = method(
        &c,
        &m,
        "applyfunc",
        &[Value::callable(&c, Record(seen.clone()))],
        &[],
    )
    .unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        vec![c.int(2), c.int(4), c.int(3), c.zero()]
    );
    let Value::List(values) = method(&c, &mapped, "values", &[], &[]).unwrap() else {
        panic!("values list")
    };
    let entries = values
        .into_iter()
        .map(|v| {
            let Value::Expr(e) = v else {
                panic!("expression value")
            };
            e
        })
        .collect::<Vec<_>>();
    assert_eq!(entries, vec![c.int(2), c.int(4), c.int(3)]);
}
