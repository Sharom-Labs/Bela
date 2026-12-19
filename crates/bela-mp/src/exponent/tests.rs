use super::*;

#[test]
fn operations_match_arbitrary_integers_across_word_boundaries() {
    let huge = Int::from(10).pow(1084);
    let values = [
        Int::from(i64::MIN) - 1,
        Int::from(i64::MIN),
        (-2).into(),
        (-1).into(),
        0.into(),
        1.into(),
        2.into(),
        Int::from(i64::MAX),
        Int::from(i64::MAX) + 1,
        huge.clone(),
        -huge,
    ];
    for a in &values {
        let x = Exponent::from(a.clone());
        assert_eq!(x.to_big(), *a);
        assert_eq!((-&x).to_big(), -a);
        for b in &values {
            let y = Exponent::from(b.clone());
            assert_eq!(x.cmp(&y), a.cmp(b));
            assert_eq!((&x + &y).to_big(), a + b);
            assert_eq!((&x - &y).to_big(), a - b);
            assert_eq!((&x * &y).to_big(), a * b);
            if *b != Int::from(0) {
                assert_eq!((&x / &y).to_big(), a / b);
                assert_eq!((&x % &y).to_big(), a % b);
            }
        }
        for divisor in [i64::MIN, -3, -1, 1, 2, 3, i64::MAX] {
            let q = x.div_euclid(divisor);
            let r = x.rem_euclid(divisor);
            assert!(r >= 0);
            assert_eq!(q.to_big() * divisor + r, *a);
        }
    }
}

#[test]
fn arithmetic_canonicalizes_back_to_inline_storage() {
    let n = Exponent::from(Int::from(i64::MAX) + 1);
    assert_eq!((&n - 1).to_i64(), Some(i64::MAX));
    assert_eq!((&n - &n).to_i64(), Some(0));
    assert!(matches!(Exponent::from(42).0, Repr::Small(42)));
}
