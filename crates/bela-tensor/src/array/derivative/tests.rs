use super::*;

#[test]
fn axes_values_and_sparse_storage() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let y = ctx.symbol("y");
    let variables = Array {
        shape: vec![2, 1],
        storage: Storage::Dense(vec![x.clone(), y.clone()]),
    };
    for sparse in [false, true] {
        let values = vec![ctx.pow(&x, &ctx.int(2)).unwrap(), ctx.zero(), y.clone()];
        let expression = Array {
            shape: vec![3],
            storage: if sparse {
                Storage::Sparse(BTreeMap::from([(0, values[0].clone()), (2, y.clone())]))
            } else {
                Storage::Dense(values)
            },
        };
        let result = derive_by_array(
            &ctx,
            &expression,
            &variables,
            true,
            |v| ctx.diff_wrt(v),
            |e, v| ctx.diff1(e, v),
        )
        .unwrap();
        assert_eq!(result.shape, [2, 1, 3]);
        let expected = BTreeMap::from([(0, ctx.mul_(vec![ctx.int(2), x.clone()])), (5, ctx.one())]);
        match result.storage {
            Storage::Sparse(data) => assert_eq!(data, expected),
            Storage::Dense(data) => {
                assert_eq!(data.len(), 6);
                for (i, value) in data.iter().enumerate() {
                    assert_eq!(value, expected.get(&i).unwrap_or(&ctx.zero()));
                }
            }
        }
    }
}

#[test]
fn empty_axes_and_overflow_are_not_materialized() {
    let ctx = Context::new();
    let expression = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![ctx.one(), ctx.one()]),
    };
    let variables = Array {
        shape: vec![0, 3],
        storage: Storage::Dense(vec![]),
    };
    let result = derive_by_array(
        &ctx,
        &expression,
        &variables,
        true,
        |_| -> crate::Result<bool> { panic!("empty variables") },
        |_, _| panic!("empty gradient"),
    )
    .unwrap();
    assert_eq!(result.shape, [0, 3, 2]);
    assert!(matches!(result.storage, Storage::Dense(values) if values.is_empty()));
    let expression = Array {
        shape: vec![usize::MAX],
        storage: Storage::Sparse(BTreeMap::new()),
    };
    let variables = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![ctx.symbol("x"), ctx.symbol("y")]),
    };
    let result = derive_by_array(
        &ctx,
        &expression,
        &variables,
        true,
        |_| panic!("overflow before validation"),
        |_, _| panic!("overflow before differentiation"),
    );
    assert!(matches!(result, Err(Error::InvalidArgument(s)) if s=="array size overflow"));
}

#[test]
fn invalid_sparse_variables_and_scalar_protocol() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let expression = Array {
        shape: vec![],
        storage: Storage::Dense(vec![x.clone()]),
    };
    let variables = Array {
        shape: vec![2],
        storage: Storage::Sparse(BTreeMap::from([(0, x.clone())])),
    };
    let result = derive_by_array(
        &ctx,
        &expression,
        &variables,
        true,
        |_| panic!("must reject holes first"),
        |_, _| panic!("must not differentiate"),
    );
    assert!(matches!(result, Err(Error::InvalidArgument(s)) if s=="cannot derive by this array"));
    let scalar = Array {
        shape: vec![],
        storage: Storage::Dense(vec![x]),
    };
    let result = derive_by_array(
        &ctx,
        &expression,
        &scalar,
        false,
        |_| panic!("scalar validation belongs to diff"),
        |_, _| Err(Error::Type("scalar protocol error".into())),
    );
    assert!(matches!(result, Err(Error::Type(s)) if s=="scalar protocol error"));
}
