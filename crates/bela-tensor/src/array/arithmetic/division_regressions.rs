use super::*;
#[test]
fn sparse_division_retains_explicit_zero_coordinates() {
    let c = Context::new();
    let a = Array {
        shape: vec![2],
        storage: Storage::Sparse([(0, c.int(1)), (1, c.int(2))].into()),
    };
    let result = elementwise(
        &c,
        &a,
        Operand::Scalar(&c.special(crate::Special::Infinity)),
        Operation::Divide,
    )
    .unwrap();
    let Storage::Sparse(values) = &result.storage else {
        panic!("zero-preserving quotient densified")
    };
    assert_eq!(values.len(), 2);
    assert!(values.values().all(Expr::is_zero));
    let packed = super::super::expr::pack_stored(&c, result).unwrap();
    let Storage::Sparse(values) = super::super::expr::read(&packed).unwrap().storage else {
        panic!("lost sparse class")
    };
    assert_eq!(values.len(), 2);
}
