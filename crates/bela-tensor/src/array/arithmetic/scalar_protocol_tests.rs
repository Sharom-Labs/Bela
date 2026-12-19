use super::*;
#[test]
fn sparse_zero_scalars_short_circuit_and_nan_does_not_visit_implicit_zeros() {
    let c = Context::new();
    let a = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse([(2, c.one())].into()),
    };
    for op in [Operation::Multiply, Operation::ReverseMultiply] {
        let result = elementwise(&c, &a, Operand::Scalar(&c.float(0.0)), op).unwrap();
        assert!(matches!(result.storage, Storage::Sparse(v) if v.is_empty()));
        let result = elementwise(&c, &a, Operand::Scalar(&c.nan()), op).unwrap();
        assert!(matches!(result.storage, Storage::Sparse(v) if v.len()==1 && v[&2]==c.nan()));
    }
    let empty = Array {
        shape: a.shape,
        storage: Storage::Sparse(Default::default()),
    };
    let result = elementwise(
        &c,
        &empty,
        Operand::Scalar(&c.boolean(false)),
        Operation::Divide,
    )
    .unwrap();
    assert!(matches!(result.storage, Storage::Sparse(v) if v.is_empty()));
}
#[test]
fn sparse_products_preserve_stored_zeros_and_noncommutative_factor_order() {
    let c = Context::new();
    let a = c
        .symbol_with("A", &[(crate::assume::Fact::Commutative, false)])
        .unwrap();
    let b = c
        .symbol_with("B", &[(crate::assume::Fact::Commutative, false)])
        .unwrap();
    let array = Array {
        shape: vec![3],
        storage: Storage::Sparse([(0, c.zero()), (1, a.clone())].into()),
    };
    for op in [Operation::Multiply, Operation::ReverseMultiply] {
        let result = elementwise(&c, &array, Operand::Scalar(&b), op).unwrap();
        let Storage::Sparse(v) = result.storage else {
            panic!("sparse result")
        };
        assert_eq!(v.len(), 2);
        assert_eq!(v[&0], c.zero());
        assert_eq!(v[&1], c.py_mul(&b, &a).unwrap());
        assert_ne!(v[&1], c.py_mul(&a, &b).unwrap());
    }
}
#[test]
fn dense_primitive_cells_keep_reflected_operator_provenance() {
    let c = Context::new();
    let array = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.one()]),
    };
    let zero = c.float(0.0);
    let result = elementwise_typed(
        &c,
        &array,
        Operand::Scalar(&zero),
        Operation::Multiply,
        |_| CellKind::Primitive,
    )
    .unwrap();
    assert_eq!(
        dense(&c, &result).unwrap().as_slice(),
        std::slice::from_ref(&zero)
    );
    let result = elementwise_typed(
        &c,
        &array,
        Operand::Scalar(&zero),
        Operation::ReverseMultiply,
        |_| CellKind::Primitive,
    )
    .unwrap();
    assert_eq!(dense(&c, &result).unwrap(), [c.zero()]);
    let floats = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![zero.clone()]),
    };
    assert_eq!(
        elementwise(&c, &floats, Operand::Scalar(&zero), Operation::Divide).unwrap_err(),
        Error::ZeroDivision(String::new())
    );
    let result = elementwise_typed(
        &c,
        &floats,
        Operand::Scalar(&zero),
        Operation::Divide,
        |_| CellKind::Primitive,
    )
    .unwrap();
    assert_eq!(dense(&c, &result).unwrap(), [c.nan()]);
}
