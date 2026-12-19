use super::MonomialOrder as O;

#[test]
fn keys() {
    assert_eq!(O::Grlex.key(&[1, 2, 3]), vec![6, 1, 2, 3]);
    assert_eq!(O::Grevlex.key(&[1, 2, 3]), vec![6, -3, -2, -1]);
    assert_eq!(O::Ilex.key(&[1, 2, 3]), vec![-1, -2, -3]);
    assert!(O::Grevlex.cmp(&[0, 1, 1], &[0, 0, 2]).is_gt());
}
