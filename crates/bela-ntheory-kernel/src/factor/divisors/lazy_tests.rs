use super::*;
#[test]
fn lazy_divisors_have_source_order_and_boundaries() {
    let expected = [1, 2, 4, 8, 3, 6, 12, 24, 5, 10, 20, 40, 15, 30, 60, 120];
    assert_eq!(
        Divisors::new(big(120), false).collect::<Vec<_>>(),
        expected.into_iter().map(big).collect::<Vec<_>>()
    );
    assert_eq!(
        Divisors::new(big(120), true).collect::<Vec<_>>(),
        expected[..15].iter().copied().map(big).collect::<Vec<_>>()
    );
    for n in 0..200 {
        let mut got = Divisors::new(big(n), false).collect::<Vec<_>>();
        got.sort();
        let want = (1..=n).filter(|d| n % d == 0).map(big).collect::<Vec<_>>();
        assert_eq!(got, want);
    }
}
#[test]
fn billions_of_divisors_need_only_factor_count_state() {
    let n = [2, 3, 5, 7, 11, 13, 17, 19]
        .into_iter()
        .map(|p| big(p).pow(15))
        .product();
    let mut iterator = Divisors::new(n, false);
    assert!(!iterator.initialized);
    assert!(iterator.digits.is_empty());
    assert_eq!(iterator.next(), Some(big(1)));
    assert_eq!(iterator.next(), Some(big(2)));
    assert_eq!(iterator.next(), Some(big(4)));
    assert_eq!(iterator.digits.len(), 8); // 16^8 divisors, not allocated.
}
