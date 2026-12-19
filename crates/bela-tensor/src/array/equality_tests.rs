use super::*;
#[test]
fn sparse_equality_compares_stored_zeros_but_mixed_storage_uses_values() {
    let c = crate::Context::new();
    let omitted = Array {
        shape: vec![2],
        storage: Storage::Sparse(Default::default()),
    };
    let stored = Array {
        shape: vec![2],
        storage: Storage::Sparse([(0, c.zero())].into()),
    };
    let dense = Array {
        shape: vec![2],
        storage: Storage::Dense(vec![c.zero(), c.zero()]),
    };
    assert!(!equal(&c, &stored, &omitted));
    assert!(equal(&c, &stored, &dense));
    assert!(equal(&c, &dense, &stored));
}
#[test]
fn billion_element_sparse_equality_never_densifies() {
    let c = crate::Context::new();
    let a = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse([(123, c.int(7))].into()),
    };
    assert!(equal(&c, &a, &a.clone()));
    let b = Array {
        shape: vec![1_000_000_000],
        storage: Storage::Sparse([(124, c.int(7))].into()),
    };
    assert!(!equal(&c, &a, &b));
}
