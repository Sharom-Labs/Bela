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

#[test]
fn residues_never_rule_out_a_power() {
    let base: BigInt = (BigInt::from(1) << 300u32) + 12_345;
    for k in [2, 3, 4, 6, 7, 12, 13] {
        let n = num_traits::pow(base.clone(), k as usize);
        assert!(may_be_power(&n, k));
        // Bases that are multiples of the primes of the test.
        let multiple: BigInt = (1..60).map(|m| BigInt::from(2 * k * m + 1)).product();
        assert!(may_be_power(
            &num_traits::pow(multiple * &base, k as usize),
            k
        ));
        assert_eq!(perfect_power_max(&n, 2), Some((base.clone(), k)));
        assert_eq!(perfect_power_max(&(n + 2), 2), None);
    }
    let ruled_out = (3..200u64).step_by(2).filter(|&k| !may_be_power(&base, k));
    assert!(ruled_out.count() > 90);
}

#[test]
fn roots_of_huge_numbers_count_as_work() {
    let n: BigInt = num_traits::pow(BigInt::from(10), 40_000) + 1;
    let (_, used) = bela_par::work::limited(1_000, || perfect_power_max(&n, 2));
    assert!(used.is_none());
    // Small ones are as good as free.
    let n = num_traits::pow(BigInt::from(1_000_003), 7);
    let (found, used) = bela_par::work::limited(1_000, || perfect_power_max(&n, 2));
    assert_eq!(found, Some((BigInt::from(1_000_003), 7)));
    assert!(used.is_some());
}
