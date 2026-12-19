use super::*;
#[test]
fn runs_and_bins() {
    assert_eq!(
        collect_runs([1, 2, 0, 3].into_iter().map(Ok), |a, b| Ok::<_, ()>(a > b)).unwrap(),
        vec![vec![1, 2], vec![0, 3]]
    );
    assert_eq!(bin_index(-1, 3).unwrap(), 2);
    assert_eq!(bin_index(-4, 3).unwrap_err().kind, ErrorKind::Index);
    assert_eq!(bin_ranges(&[(1, 2), (3, 1)]), vec![0..1, 1..2, 2..5]);
    assert_eq!(
        product_of_powers(
            [Ok((2u64, 2u64)), Ok((3, 1))],
            1,
            |b, n| Ok::<_, ()>(b.pow(n as u32)),
            |a, b| Ok(a * b)
        )
        .unwrap(),
        12
    );
    assert!(secure_index(0).is_err());
    assert_eq!(secure_index(1).unwrap(), 0);
}
