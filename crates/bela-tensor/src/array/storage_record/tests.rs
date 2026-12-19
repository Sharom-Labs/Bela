use super::*;
#[test]
fn sparse_writes_keep_order_and_return_displaced_owners() {
    let c = Context::new();
    let mut r = StorageRecord {
        a: Array {
            shape: vec![3],
            storage: Storage::Sparse([(2, c.integer(5)), (0, c.integer(3))].into()),
        },
        order: vec![2, 0],
        valueless: false,
        raw: [(2, "retained owner")].into(),
    };
    let (owners, expressions) = r.assign(&c, vec![2], vec![c.integer(0)]);
    assert_eq!(owners, vec!["retained owner"]);
    assert_eq!(expressions, vec![c.integer(5)]);
    assert_eq!(r.order, vec![0]);
    drop(r.assign(&c, vec![2], vec![c.integer(7)]));
    assert_eq!(r.order, vec![0, 2]);
    assert!(r.raw.is_empty());
}
