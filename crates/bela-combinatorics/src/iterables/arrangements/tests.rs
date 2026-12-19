use super::*;

#[test]
fn arrangements_are_lexicographic() {
    let v: Vec<Vec<usize>> = Arrangements::new(vec![2, 1], 3).collect();
    assert_eq!(v, vec![vec![0, 0, 1], vec![0, 1, 0], vec![1, 0, 0]]);
    let v: Vec<Vec<usize>> = Arrangements::new(vec![1, 1, 1], 2).collect();
    assert_eq!(
        v,
        vec![
            vec![0, 1],
            vec![0, 2],
            vec![1, 0],
            vec![1, 2],
            vec![2, 0],
            vec![2, 1]
        ]
    );
    assert_eq!(Arrangements::new(vec![1], 2).count(), 0);
}

#[test]
fn combinations_and_count_vectors() {
    let v: Vec<Vec<usize>> = Combinations::new(4, 2).collect();
    assert_eq!(v.len(), 6);
    assert_eq!(v[0], vec![0, 1]);
    assert_eq!(v[5], vec![2, 3]);
    assert_eq!(
        Combinations::new(2, 0).collect::<Vec<_>>(),
        vec![Vec::<usize>::new()]
    );
    // multiset_combinations('aabbb', 3): aab, abb, bbb as counts.
    let v: Vec<Vec<usize>> = CountVectors::new(vec![2, 3], 3).collect();
    assert_eq!(v, vec![vec![2, 1], vec![1, 2], vec![0, 3]]);
}
