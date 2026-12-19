#[test]
fn subset_order() {
    crate::test_support::install_subsystems();
    assert!(super::subsets(0).is_empty());
    assert_eq!(super::subsets(2), vec![vec![1, 0], vec![0, 1], vec![1, 1]]);
}
