use super::*;
fn term(mantissa: i64, exponent: Int, _accuracy: i64) -> Term {
    let mantissa = Int::from(mantissa);
    Term {
        bitcount: bitcount(&mantissa).into(),
        mantissa,
        exponent,
    }
}
#[test]
fn exact_cancellation() {
    let terms = [term(1, 0.into(), 20), term(-1, 0.into(), 10)];
    assert_eq!(
        accumulate(&terms, &20.into()).unwrap().unwrap(),
        Sum {
            mantissa: 0.into(),
            exponent: 0.into(),
        }
    );
}
#[test]
fn huge_exponents_need_no_huge_shift() {
    let huge: Int = Int::from(1) << 200;
    for terms in [
        vec![term(1, 0.into(), 20), term(1, huge.clone(), 20)],
        vec![term(1, huge.clone(), 20), term(1, 0.into(), 20)],
    ] {
        let sum = accumulate(&terms, &20.into()).unwrap().unwrap();
        assert_eq!(sum.mantissa, 1.into());
        assert_eq!(sum.exponent, huge);
    }
}
#[test]
fn cancellation_then_small_term_resets_the_exponent() {
    let terms = [
        term(1, 1000.into(), 20),
        term(-1, 1000.into(), 20),
        term(3, 0.into(), 20),
    ];
    let sum = accumulate(&terms, &20.into()).unwrap().unwrap();
    assert_eq!(sum.mantissa, 3.into());
    assert_eq!(sum.exponent, 0.into());
}
