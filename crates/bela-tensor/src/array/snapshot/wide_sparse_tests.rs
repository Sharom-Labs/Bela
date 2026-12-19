use super::*;

#[test]
fn logical_sparse_product_size_does_not_require_dense_allocation() {
    let c = Context::new();
    let side = usize::MAX / 2 + 1;
    let array = Array {
        shape: vec![side],
        storage: Storage::Sparse([(0, c.integer(2))].into()),
    };
    let product = super::super::ops::product(&c, &[array.clone(), array], true).unwrap();
    assert_eq!(product.shape, vec![side, side]);
    assert!(size(&product.shape).is_err());
    let snapshot = Snapshot::checked(product, vec![0], Class::ImmutableSparse, false).unwrap();
    assert!(
        matches!(&snapshot.array.storage, Storage::Sparse(data) if data.len() == 1 && data[&0] == c.integer(4))
    );
}

#[test]
fn sparse_product_still_checks_actual_stored_index_overflow() {
    let c = Context::new();
    let array = Array {
        shape: vec![usize::MAX],
        storage: Storage::Sparse([(usize::MAX - 1, c.one())].into()),
    };
    let right = Array {
        shape: vec![3],
        storage: Storage::Sparse([(2, c.one())].into()),
    };
    assert!(
        matches!(super::super::ops::product(&c, &[array, right], true), Err(Error::InvalidArgument(message)) if message == "array index overflow")
    );
}
