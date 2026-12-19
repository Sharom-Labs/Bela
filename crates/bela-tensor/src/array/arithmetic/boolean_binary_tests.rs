use super::*;
#[test]
fn boolean_binary_slots_coerce_only_builtin_bools_and_numeric_integer_peers() {
    let c = Context::new();
    let a = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.boolean(true)]),
    };
    let b = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.one()]),
    };
    let sum = elementwise_binary_typed(
        &c,
        &a,
        Operand::Array(&b),
        Operation::Add,
        |_| CellKind::Boolean(true),
        |_| CellKind::Primitive,
    )
    .unwrap();
    assert_eq!(dense(&c, &sum).unwrap(), [c.int(2)]);
    let float = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.float(1.5)]),
    };
    assert_eq!(
        elementwise_binary_typed(
            &c,
            &a,
            Operand::Array(&float),
            Operation::Subtract,
            |_| CellKind::Boolean(true),
            |_| CellKind::Symbolic
        )
        .unwrap_err(),
        Error::Type("unsupported operand type(s) for -: 'bool' and 'Float'".into())
    );
    assert_eq!(
        elementwise(&c, &a, Operand::Array(&b), Operation::Add).unwrap_err(),
        Error::Type("BooleanAtom not allowed in this context.".into())
    );
}
#[test]
fn sparse_implicit_integer_zero_preserves_reflected_float_zero_without_densifying() {
    let c = Context::new();
    let a = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse(Default::default()),
    };
    let b = Array {
        shape: a.shape.clone(),
        storage: Storage::Sparse([(7, c.float(0.0))].into()),
    };
    for op in [Operation::Add, Operation::Subtract] {
        let result = elementwise(&c, &a, Operand::Array(&b), op).unwrap();
        let Storage::Sparse(values) = result.storage else {
            panic!("densified binary provenance")
        };
        assert_eq!(values.len(), 1);
        assert_eq!(values[&7], c.float(0.0));
    }
}
#[test]
fn symbolic_nan_left_runs_before_boolean_atom_checks() {
    let c = Context::new();
    let a = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.nan()]),
    };
    let b = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.boolean(false)]),
    };
    let result = elementwise(&c, &a, Operand::Array(&b), Operation::Add).unwrap();
    assert_eq!(dense(&c, &result).unwrap(), [c.nan()]);
    assert_eq!(
        elementwise(&c, &b, Operand::Array(&a), Operation::Add).unwrap_err(),
        Error::Type("BooleanAtom not allowed in this context.".into())
    );
}
