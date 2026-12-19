use super::*;

fn pp(p: i64, q: i64, c: Option<&[u64]>, big_: bool) -> Option<((i64, i64), u64)> {
    perfect_power_rational(&p.into(), &q.into(), c, big_, true)
        .map(|((a, b), e)| ((i64::try_from(a).unwrap(), i64::try_from(b).unwrap()), e))
}

#[test]
fn signs_and_rationals() {
    assert_eq!(pp(-64, 1, None, true), Some(((-4, 1), 3)));
    assert_eq!(pp(-16, 1, None, true), None);
    assert_eq!(pp(-1024, 1, None, false), Some(((-4, 1), 5)));
    assert_eq!(pp(1, 64, None, true), Some(((1, 2), 6)));
    assert_eq!(pp(4, 9, None, true), Some(((2, 3), 2)));
    assert_eq!(pp(16, 81, Some(&[2]), true), Some(((4, 9), 2)));
    assert_eq!(pp(-8, 27, None, true), Some(((-2, 3), 3)));
    assert_eq!(pp(64, 1, None, false), Some(((8, 1), 2)));
}
