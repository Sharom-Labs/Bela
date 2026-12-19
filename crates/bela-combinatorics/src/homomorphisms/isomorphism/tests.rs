use super::permutations;

#[test]
fn search_candidates_are_lazy_and_in_upstream_order() {
    assert_eq!(
        permutations(3, 2).collect::<Vec<_>>(),
        vec![
            vec![0, 1],
            vec![0, 2],
            vec![1, 0],
            vec![1, 2],
            vec![2, 0],
            vec![2, 1],
        ]
    );
    assert_eq!(
        permutations(3, 0).collect::<Vec<_>>(),
        vec![Vec::<usize>::new()]
    );
    assert_eq!(permutations(2, 3).next(), None);
    assert_eq!(
        permutations(100, 99).next().unwrap(),
        (0..99).collect::<Vec<_>>()
    );
}
