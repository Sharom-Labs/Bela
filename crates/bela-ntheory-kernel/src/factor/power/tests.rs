use super::*;

#[test]
fn powers() {
    for x in [2i64, 3, 5, 6, 7, 12, 15, 105, 100003] {
        for y in 2..40u64 {
            let n = num_traits::pow(big(x), y as usize);
            assert_eq!(perfect_power_max(&n, 2), Some((big(x), y)), "{x}**{y}");
            assert_eq!(perfect_power_max(&(&n * 101), 2), None);
        }
    }
    let n = num_traits::pow(big(5), 4) * num_traits::pow(big(101), 6);
    assert_eq!(perfect_power_max(&n, 2), Some((big(25 * 1030301), 2)));
    assert!(BigInt::zero() < big(1));
}
