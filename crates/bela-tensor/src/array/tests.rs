use super::*;
#[test]
fn geometry() {
    assert_eq!(size(&[]), Ok(1));
    assert_eq!(size(&[2, 0, 3]), Ok(0));
    assert_eq!(coordinates(17, &[2, 3, 4]), vec![1, 1, 1]);
    assert_eq!(
        selection(&[2, 3], &[Axis::Integer(-1)]),
        Ok((vec![3], vec![3, 4, 5]))
    );
    assert!(selection(&[], &[Axis::Integer(0)]).is_err());
    assert!(groups(&[2, 3], &[vec![0, 1]]).is_err());
    assert!(groups(&[2, 2], &[vec![0, 0]]).is_err());
}
