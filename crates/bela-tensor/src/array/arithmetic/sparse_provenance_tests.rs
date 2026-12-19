use super::*;
#[test]
fn sparse_provenance_is_queried_only_for_stored_coordinates() {
    let c = Context::new();
    let array = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse([(7, c.float(0.0))].into()),
    };
    let result = elementwise_typed(
        &c,
        &array,
        Operand::Scalar(&c.float(0.0)),
        Operation::Divide,
        |index| {
            assert_eq!(index, 7);
            CellKind::Primitive
        },
    )
    .unwrap();
    let Storage::Sparse(values) = result.storage else {
        panic!("densified provenance")
    };
    assert_eq!(values.len(), 1);
    assert_eq!(values[&7], c.nan());
}
#[test]
fn reflected_infinity_and_symbolic_infinity_keep_distinct_division_slots() {
    let c = Context::new();
    let array = Array {
        shape: vec![1],
        storage: Storage::Sparse([(0, c.oo())].into()),
    };
    let zero = c.float(0.0);
    let primitive = elementwise_typed(
        &c,
        &array,
        Operand::Scalar(&zero),
        Operation::Divide,
        |_| CellKind::Primitive,
    )
    .unwrap();
    let symbolic = elementwise(&c, &array, Operand::Scalar(&zero), Operation::Divide).unwrap();
    assert_eq!(dense(&c, &primitive).unwrap(), [c.zoo()]);
    assert_eq!(dense(&c, &symbolic).unwrap(), [c.oo()]);
}
#[test]
fn sparse_boolean_cells_use_numeric_multiplication_but_not_numeric_division() {
    let c = Context::new();
    let array = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse([(3, c.boolean(false)), (8, c.boolean(true))].into()),
    };
    let kind = |index| CellKind::Boolean(index == 8);
    let two = c.int(2);
    let result =
        elementwise_typed(&c, &array, Operand::Scalar(&two), Operation::Multiply, kind).unwrap();
    let Storage::Sparse(values) = result.storage else {
        panic!("sparse bool product")
    };
    assert_eq!(values[&3], c.zero());
    assert_eq!(values[&8], two);
    assert_eq!(
        elementwise_typed(
            &c,
            &array,
            Operand::Scalar(&c.one()),
            Operation::Divide,
            kind
        )
        .unwrap_err(),
        Error::Type("unsupported operand type(s) for /: 'bool' and 'One'".into())
    );
}
