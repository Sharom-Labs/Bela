use super::*;

#[test]
fn logarithmic_fibonacci_matches_recurrence() {
    let (mut a, mut b) = (Int::zero(), Int::one());
    for n in 0..=2000 {
        assert_eq!(ifib(n), a, "index {n}");
        let next = &a + &b;
        a = b;
        b = next;
    }
}
