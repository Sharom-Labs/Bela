use super::py_set_order;

#[test]
fn matches_cpython() {
    crate::test_support::install_subsystems();
    // Orders printed by CPython 3.14 for `set()` built by `add`.
    assert_eq!(py_set_order([3, 1, 2]), vec![1, 2, 3]);
    assert_eq!(py_set_order([-2, -1]), vec![-2, -1]);
    assert_eq!(py_set_order([-1, -2]), vec![-1, -2]);
    assert_eq!(py_set_order([1, -3, -2]), vec![1, -3, -2]);
    assert_eq!(py_set_order([9, 1]), vec![9, 1]);
    assert_eq!(py_set_order([1, 9]), vec![1, 9]);
    assert_eq!(py_set_order([2, 2, 2]), vec![2]);
    assert_eq!(py_set_order(0..12).len(), 12);
}

#[test]
fn set_update_matches_cpython() {
    crate::test_support::install_subsystems();
    let merge = |a, b| super::py_set_union_order_by(a, b, |v| super::py_hash(*v));
    assert_eq!(merge(vec![], vec![9, 1]), vec![9, 1]);
    assert_eq!(merge(vec![1, 9], vec![17, 33]), vec![1, 33, 9, 17]);
    assert_eq!(
        merge(vec![0, 1, 2, 3], (0..20).collect::<Vec<_>>()),
        (0..20).collect::<Vec<_>>()
    );
    assert_eq!(
        merge(vec![1, 9, 17, 33, 65], vec![-1, -2, 129]),
        vec![65, 1, 33, 129, 9, 17, -2, -1]
    );
    assert_eq!(
        merge(vec![], (0..20).collect::<Vec<_>>()),
        (0..20).collect::<Vec<_>>()
    );
    assert_eq!(
        merge(vec![1, 9, 17, 33, 65], vec![65, 33, 17, 9, 1]),
        vec![65, 1, 33, 9, 17]
    );
}
