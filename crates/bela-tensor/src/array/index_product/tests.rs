use super::IndexProduct;
#[test]
fn order_empty_and_extreme_endpoints() {
    assert_eq!(
        IndexProduct::new(vec![(1, 2), (3, 4)]).collect::<Vec<_>>(),
        vec![vec![1, 3], vec![1, 4], vec![2, 3], vec![2, 4]]
    );
    assert_eq!(
        IndexProduct::new(vec![]).collect::<Vec<_>>(),
        vec![Vec::<i64>::new()]
    );
    assert_eq!(IndexProduct::new(vec![(2, 1)]).count(), 0);
    assert_eq!(
        IndexProduct::new(vec![(i64::MAX, i64::MAX)]).collect::<Vec<_>>(),
        vec![vec![i64::MAX]]
    );
}
