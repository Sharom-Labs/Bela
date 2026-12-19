use super::*;
use num_complex::Complex64;
#[test]
fn sparse_complex_result_is_sympified_after_builtin_arithmetic() {
    let c = Context::new();
    let a = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse([(4, c.boolean(true))].into()),
    };
    let imaginary = Complex64::new(0.0, 1.0);
    let b = Array {
        shape: a.shape.clone(),
        storage: Storage::Sparse(
            [(
                4,
                crate::number::python_complex_scalar::expression(&c, imaginary).unwrap(),
            )]
            .into(),
        ),
    };
    let result = elementwise_binary_typed(
        &c,
        &a,
        Operand::Array(&b),
        Operation::Add,
        |_| CellKind::Boolean(true),
        |_| CellKind::Complex(imaginary),
    )
    .unwrap();
    let Storage::Sparse(values) = result.storage else {
        panic!("densified complex provenance")
    };
    assert_eq!(values.len(), 1);
    assert_eq!(
        values[&4],
        crate::number::python_complex_scalar::expression(&c, Complex64::new(1.0, 1.0)).unwrap()
    );
}
#[test]
fn primitive_float_zero_is_dropped_but_reflected_symbolic_float_zero_is_kept() {
    let c = Context::new();
    let a = Array {
        shape: vec![1],
        storage: Storage::Sparse([(0, c.float(1.5))].into()),
    };
    let result = elementwise_binary_typed(
        &c,
        &a,
        Operand::Array(&a),
        Operation::Subtract,
        |_| CellKind::Float(1.5),
        |_| CellKind::Float(1.5),
    )
    .unwrap();
    assert!(matches!(result.storage, Storage::Sparse(v) if v.is_empty()));
    let zero = Array {
        shape: vec![1],
        storage: Storage::Sparse([(0, c.zero())].into()),
    };
    let float = Array {
        shape: vec![1],
        storage: Storage::Sparse([(0, c.float(0.0))].into()),
    };
    let result = elementwise_binary_typed(
        &c,
        &zero,
        Operand::Array(&float),
        Operation::Add,
        |_| CellKind::Complex(Complex64::new(0.0, 0.0)),
        |_| CellKind::Symbolic,
    )
    .unwrap();
    assert!(matches!(result.storage, Storage::Sparse(v) if v[&0] == c.float(0.0)));
}
#[test]
fn primitive_float_conversion_preserves_integer_overflow() {
    let c = Context::new();
    let huge = c.integer(num_bigint::BigInt::from(10).pow(1024));
    let a = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![huge]),
    };
    let b = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.float(1.0)]),
    };
    assert_eq!(
        elementwise_binary_typed(
            &c,
            &a,
            Operand::Array(&b),
            Operation::Add,
            |_| CellKind::Primitive,
            |_| CellKind::Float(1.0)
        )
        .unwrap_err(),
        Error::Overflow("int too large to convert to float".into())
    );
}
