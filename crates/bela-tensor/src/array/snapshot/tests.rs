use super::*;

#[test]
fn canonical_packed_payload_loses_distinct_sparse_orders() {
    let ctx = Context::new();
    let a = Array {
        shape: vec![4],
        storage: Storage::Sparse([(1, ctx.int(2)), (3, ctx.int(7))].into()),
    };
    let first = Snapshot::checked(a.clone(), vec![3, 1], Class::ImmutableSparse, false).unwrap();
    let second = Snapshot::checked(a, vec![1, 3], Class::ImmutableSparse, false).unwrap();
    assert_ne!(first.order, second.order);
    assert_eq!(
        expr::pack_stored(&ctx, first.array).unwrap(),
        expr::pack_stored(&ctx, second.array).unwrap()
    );
}

#[test]
fn valueless_rank_does_not_require_packing_or_freezing() {
    let ctx = Context::new();
    for (storage, class) in [
        (Storage::Dense(vec![]), Class::MutableDense),
        (Storage::Sparse(Default::default()), Class::MutableSparse),
    ] {
        let snapshot = Snapshot::checked(
            Array {
                shape: vec![],
                storage,
            },
            vec![],
            class,
            true,
        )
        .unwrap();
        assert_eq!(snapshot.rank(), 0);
        assert!(snapshot.freeze().is_err());
        assert!(snapshot.tolist(&ctx).is_err());
    }
    // A valueless dense receiver cannot be packed as an immutable literal.
    assert!(
        expr::pack(
            &ctx,
            Array {
                shape: vec![],
                storage: Storage::Dense(vec![])
            }
        )
        .is_err()
    );
}

#[test]
fn snapshot_validation_preserves_explicit_zeros_and_rejects_bad_order() {
    let ctx = Context::new();
    let a = Array {
        shape: vec![3],
        storage: Storage::Sparse([(2, ctx.zero())].into()),
    };
    assert!(Snapshot::checked(a.clone(), vec![], Class::ImmutableSparse, false).is_err());
    assert!(Snapshot::checked(a.clone(), vec![2, 2], Class::ImmutableSparse, false).is_err());
    let snapshot = Snapshot::checked(a, vec![2], Class::ImmutableSparse, false).unwrap();
    assert!(matches!(&snapshot.array.storage, Storage::Sparse(v) if v.len() == 1));
}

#[test]
fn tolist_matches_rank_zero_and_empty_axis_errors() {
    let ctx = Context::new();
    for sparse in [false, true] {
        for (shape, expected) in [
            (vec![], Err("index")),
            (vec![0], Ok(Nested::List(vec![]))),
            (
                vec![2, 0],
                Ok(Nested::List(vec![
                    Nested::List(vec![]),
                    Nested::List(vec![]),
                ])),
            ),
            (vec![0, 2], Err("zero")),
        ] {
            let storage = if sparse {
                Storage::Sparse(Default::default())
            } else {
                Storage::Dense(if shape.is_empty() {
                    vec![ctx.zero()]
                } else {
                    vec![]
                })
            };
            let class = if sparse {
                Class::ImmutableSparse
            } else {
                Class::ImmutableDense
            };
            let snapshot =
                Snapshot::checked(Array { shape, storage }, vec![], class, false).unwrap();
            match expected {
                Ok(expected) => assert_eq!(snapshot.tolist(&ctx).unwrap(), expected),
                Err("index") => assert!(
                    matches!(snapshot.tolist(&ctx), Err(Error::Index(message)) if message == "tuple index out of range")
                ),
                Err(_) => assert!(
                    matches!(snapshot.tolist(&ctx), Err(Error::ZeroDivision(message)) if message == "integer division or modulo by zero")
                ),
            }
        }
    }
}
