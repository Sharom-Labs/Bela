use super::*;
#[test]
fn raw_probe_and_filter_values_are_not_coerced() {
    let c = Context::new();
    let a = Array {
        shape: vec![10],
        storage: Storage::Sparse([(7, c.int(3)), (2, c.int(4))].into()),
    };
    let mut calls = vec![];
    let mut coercions = vec![];
    // The probe and the discarded cell are intentionally uncoercible.
    // The retained cell's first result is only an equality test.
    let result = applyfunc_values::<_, crate::Error>(
        &c,
        &a,
        &[7, 2],
        |index, _| {
            calls.push(index);
            Ok(match (index, calls.len()) {
                (None, _) | (Some(2), _) => (true, None),
                (Some(7), 2) => (false, None),
                _ => (false, Some(c.int(9))),
            })
        },
        |(equal, _)| Ok(*equal),
        |(_, value)| {
            let value = value.expect("must not coerce a probe/filter result");
            coercions.push(value.clone());
            Ok(value)
        },
    )
    .unwrap();
    assert_eq!(calls, [None, Some(7), Some(7), Some(2)]);
    assert_eq!(coercions, [c.int(9)]);
    assert!(matches!(result.storage, Storage::Sparse(v) if v == [(7, c.int(9))].into()));
}

#[test]
fn dense_mapping_does_not_test_callback_equality() {
    let c = Context::new();
    let a = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![c.int(1), c.int(2)]),
    };
    let result = applyfunc_values::<_, crate::Error>(
        &c,
        &a,
        &[],
        |_, e| Ok(e.clone()),
        |_| panic!("dense mapping must not compare results with zero"),
        Ok,
    )
    .unwrap();
    assert!(matches!(result.storage, Storage::Dense(v) if v == [c.int(1), c.int(2)]));
}

#[test]
fn host_equality_error_keeps_its_payload_and_stops_mapping() {
    use std::sync::Arc;
    #[derive(Debug)]
    enum Failure {
        Core(crate::Error),
        Host(Arc<()>),
    }
    impl From<crate::Error> for Failure {
        fn from(error: crate::Error) -> Self {
            Self::Core(error)
        }
    }
    let c = Context::new();
    let a = Array {
        shape: vec![4],
        storage: Storage::Sparse([(2, c.int(7))].into()),
    };
    let payload = Arc::new(());
    let mut calls = 0;
    let result = applyfunc_values::<_, Failure>(
        &c,
        &a,
        &[2],
        |_, e| {
            calls += 1;
            Ok(e.clone())
        },
        |_| Err(Failure::Host(payload.clone())),
        |_| panic!("must not coerce after failed equality"),
    );
    assert_eq!(calls, 1);
    match result {
        Err(Failure::Host(actual)) => assert!(Arc::ptr_eq(&actual, &payload)),
        Err(Failure::Core(error)) => panic!("unexpected engine error: {error}"),
        Ok(_) => panic!("expected the original host exception"),
    }
}

#[test]
fn mapping_errors_stop_at_the_first_failed_callback() {
    let c = Context::new();
    let a = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![c.int(1), c.int(2)]),
    };
    let mut calls = 0;
    let error = applyfunc(&c, &a, &[], |_, _| {
        calls += 1;
        Err(crate::Error::Type("callback failed".into()))
    })
    .unwrap_err();
    assert_eq!(calls, 1);
    assert!(matches!(error, crate::Error::Type(_)));
}
