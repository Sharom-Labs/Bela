use super::*;
#[test]
fn dense_boolean_multiplication_retains_slot_order_and_nan_asymmetry() {
    let c = Context::new();
    let array = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![c.boolean(false), c.boolean(true)]),
    };
    let kind = |index| CellKind::Boolean(index == 1);
    for op in [Operation::Multiply, Operation::ReverseMultiply] {
        let result = elementwise_typed(&c, &array, Operand::Scalar(&c.int(2)), op, kind).unwrap();
        assert_eq!(dense(&c, &result).unwrap(), [c.zero(), c.int(2)]);
    }
    for (op, expected) in [
        (
            Operation::Multiply,
            "unsupported operand type(s) for *: 'bool' and 'Float'",
        ),
        (
            Operation::ReverseMultiply,
            "unsupported operand type(s) for *: 'Float' and 'bool'",
        ),
    ] {
        assert_eq!(
            elementwise_typed(&c, &array, Operand::Scalar(&c.float(1.5)), op, kind).unwrap_err(),
            Error::Type(expected.into())
        );
    }
    assert_eq!(
        elementwise_typed(
            &c,
            &array,
            Operand::Scalar(&c.nan()),
            Operation::Multiply,
            kind
        )
        .unwrap_err(),
        Error::Type("unsupported operand type(s) for *: 'bool' and 'NaN'".into())
    );
    let result = elementwise_typed(
        &c,
        &array,
        Operand::Scalar(&c.nan()),
        Operation::ReverseMultiply,
        kind,
    )
    .unwrap();
    assert_eq!(dense(&c, &result).unwrap(), [c.nan(), c.nan()]);
}
