use super::*;

/// Without a limit, the first power has all its digits; within one, a power
/// of a billion digits isn't started.
#[test]
fn a_huge_root_power_stops_at_the_limit() {
    let c = Context::new();
    let power = |e: i64| c.pow_(&c.int(2), &c.rat(Integer::from(e), Integer::from(2)));
    let half = c.pow_(&c.int(2), &c.half());
    let small = c.mul_(vec![c.pow_(&c.int(2), &c.int(100)), half]);
    assert_eq!(power(201), small);
    let found = bela_par::work::limited(100_000, || power(8_000_000_001));
    assert!(found.is_none());
    let (value, _) = bela_par::work::limited(100_000, || power(203)).expect("a small power");
    assert_eq!(value, c.mul_(vec![c.int(2), power(201)]));
}

#[test]
fn rational_powers_respect_the_work_limit() {
    let c = Context::new();
    let ratio = c.rat(Integer::from(3), Integer::from(2));
    let square = c.rat(Integer::from(9), Integer::from(4));
    for (base, exponent) in [
        (ratio.clone(), c.int(50_000)),
        (c.int(2), c.int(-50_000)),
        (
            ratio.clone(),
            c.rat(Integer::from(100_001), Integer::from(2)),
        ),
    ] {
        assert!(bela_par::work::limited(100, || c.pow_(&base, &exponent)).is_none());
    }
    assert_eq!(c.pow_(&ratio, &c.int(2)), square);
}
