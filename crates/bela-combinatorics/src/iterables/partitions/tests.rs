use super::*;

fn dicts(n: i64, m: Option<i64>, k: Option<i64>) -> Vec<Vec<(i64, i64)>> {
    IntPartitions::new(n, m, k).collect()
}

#[test]
fn integer_partitions_in_sympy_order() {
    // [p.copy() for p in partitions(6, k=2)]
    assert_eq!(
        dicts(6, None, Some(2)),
        vec![
            vec![(2, 3)],
            vec![(2, 2), (1, 2)],
            vec![(2, 1), (1, 4)],
            vec![(1, 6)]
        ]
    );
    // partitions(6, m=2)
    assert_eq!(
        dicts(6, Some(2), None),
        vec![
            vec![(6, 1)],
            vec![(5, 1), (1, 1)],
            vec![(4, 1), (2, 1)],
            vec![(3, 2)]
        ]
    );
    assert_eq!(dicts(0, None, None), vec![vec![]]);
    assert_eq!(IntPartitions::new(10, None, None).count(), 42);
}

#[test]
fn ordered_and_binary_partitions() {
    let v: Vec<Vec<i64>> = ordered_partitions(5, None, true).map(|t| t.0).collect();
    assert_eq!(
        v,
        vec![
            vec![1, 1, 1, 1, 1],
            vec![1, 1, 1, 2],
            vec![1, 1, 3],
            vec![1, 2, 2],
            vec![1, 4],
            vec![2, 3],
            vec![5]
        ]
    );
    let v: Vec<Vec<i64>> = ordered_partitions(6, Some(3), true).map(|t| t.0).collect();
    assert_eq!(v, vec![vec![1, 1, 4], vec![1, 2, 3], vec![2, 2, 2]]);
    let b: Vec<Vec<i64>> = BinaryPartitions::new(10).unwrap().map(|t| t.0).collect();
    assert_eq!(b[0], vec![8, 2]);
    assert_eq!(b.last().unwrap(), &vec![1; 10]);
    assert_eq!(BinaryPartitions::new(16).unwrap().count(), 36);
}

#[test]
fn set_partitions_and_compositions() {
    assert_eq!(SetPartitions::new(4).count(), 15);
    let c: Vec<Vec<usize>> = Compositions::positive(4, 2).collect();
    assert_eq!(c, vec![vec![1, 3], vec![2, 2], vec![3, 1]]);
    let c: Vec<Vec<usize>> = Compositions::nonnegative(2, 2).collect();
    assert_eq!(c, vec![vec![0, 2], vec![1, 1], vec![2, 0]]);
    assert_eq!(Compositions::positive(0, 1).count(), 0);
}
