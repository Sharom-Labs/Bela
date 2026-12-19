use super::*;
#[test]
fn sparse_large_shape_stays_sparse_and_unions_coordinates() {
    let c = Context::new();
    let a = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse([(2, c.int(3))].into()),
    };
    let b = Array {
        shape: a.shape.clone(),
        storage: Storage::Sparse([(9, c.int(4))].into()),
    };
    let sum = elementwise(&c, &a, Operand::Array(&b), Operation::Add).unwrap();
    let Storage::Sparse(values) = sum.storage else {
        panic!("densified sparse sum")
    };
    assert_eq!(values.len(), 2);
    assert_eq!(values[&2], c.int(3));
    assert_eq!(values[&9], c.int(4));
    let scaled = elementwise(&c, &a, Operand::Scalar(&c.int(2)), Operation::Multiply).unwrap();
    let Storage::Sparse(values) = scaled.storage else {
        panic!("densified sparse product")
    };
    assert_eq!(values.len(), 1);
    assert_eq!(values[&2], c.int(6));
}
#[test]
fn dense_results_and_shape_errors() {
    let c = Context::new();
    let a = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![c.int(3), c.int(6)]),
    };
    let divided = elementwise(&c, &a, Operand::Scalar(&c.int(3)), Operation::Divide).unwrap();
    assert_eq!(dense(&c, &divided).unwrap(), vec![c.int(1), c.int(2)]);
    let b = Array {
        shape: vec![1],
        storage: Storage::Dense(vec![c.int(1)]),
    };
    assert!(
        matches!(elementwise(&c,&a,Operand::Array(&b),Operation::Add),Err(Error::InvalidArgument(e)) if e=="array shape mismatch")
    );
}
