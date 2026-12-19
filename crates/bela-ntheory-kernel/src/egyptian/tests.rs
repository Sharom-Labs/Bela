use super::*;

#[test]
fn duplicate_expansions_match_known_values() {
    let (x, y) = (BigInt::from(2), BigInt::from(3));
    assert_eq!(graham_jewett(&x, &y).unwrap(), [3, 4, 12].map(BigInt::from));
    assert_eq!(takenouchi(&x, &y).unwrap(), [2, 6].map(BigInt::from));
    for (y, expected) in [(6, vec![3, 6]), (7, vec![4, 7, 28])] {
        assert_eq!(
            takenouchi(&BigInt::from(3), &BigInt::from(y)).unwrap(),
            expected.into_iter().map(BigInt::from).collect::<Vec<_>>()
        );
    }
}

#[test]
fn oversized_initial_count_fails_without_allocating() {
    let huge = BigInt::one() << 100usize;
    assert_eq!(graham_jewett(&huge, &BigInt::from(3)), Err(AllocationError));
    assert_eq!(takenouchi(&huge, &BigInt::from(3)), Err(AllocationError));
    let large = BigInt::from(10_000_000);
    assert_eq!(
        graham_jewett(&large, &BigInt::from(3)),
        Err(AllocationError)
    );
    assert_eq!(takenouchi(&large, &BigInt::from(3)), Err(AllocationError));
}

#[test]
fn denominator_storage_is_counted_before_cloning() {
    let y = BigInt::one() << 8192usize;
    let x = BigInt::from(100_000);
    assert_eq!(graham_jewett(&x, &y), Err(AllocationError));
    assert_eq!(takenouchi(&x, &y), Err(AllocationError));
}

#[test]
fn allocation_budget_checks_growth_and_overflow() {
    assert!(check_allocation(100, 10_000).is_ok());
    assert_eq!(check_allocation(usize::MAX, u64::MAX), Err(AllocationError));
    assert_eq!(
        check_allocation(1, (MAX_WORK_BYTES * 8) as u64),
        Err(AllocationError)
    );
}

#[test]
fn negative_counts_keep_python_empty_range_behavior() {
    let x = -(BigInt::one() << 100usize);
    assert_eq!(graham_jewett(&x, &BigInt::from(3)).unwrap(), vec![]);
    assert_eq!(takenouchi(&x, &BigInt::from(3)).unwrap(), vec![]);
}
