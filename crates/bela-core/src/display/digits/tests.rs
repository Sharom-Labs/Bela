use super::*;
#[test]
fn checked_integer_decimal_limits_exclude_signs_and_count_exactly() {
    let boundary = BigInt::from(10).pow(640);
    assert!(checked_integer_string(&boundary, 640).is_err());
    assert_eq!(checked_integer_string(&boundary, 641).unwrap().len(), 641);
    assert_eq!(
        checked_integer_string(&(-boundary.clone()), 641)
            .unwrap()
            .len(),
        642
    );
    assert_eq!(
        checked_integer_string(&(&boundary - 1), 640).unwrap().len(),
        640
    );
    assert_eq!(checked_integer_string(&boundary, 0).unwrap().len(), 641);
    assert_eq!(checked_integer_string(&0.into(), 640).unwrap(), "0");
}
