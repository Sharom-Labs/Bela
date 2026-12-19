use super::*;
#[test]
fn all_offsets_roundtrip() {
    for shape in [vec![], vec![1], vec![2, 3], vec![2, 3, 4], vec![2, 0, 3]] {
        for i in 0..size(&shape).unwrap() {
            assert_eq!(offset(&coordinates(i, &shape), &shape), i);
        }
    }
}
#[test]
fn slice_order_and_partial_axes() {
    let axes = [Axis::Slice(vec![1, 0]), Axis::Integer(-1)];
    assert_eq!(
        selection(&[2, 3, 2], &axes),
        Ok((vec![2, 2], vec![10, 11, 4, 5]))
    );
    assert_eq!(selection(&[2, 0, 3], &[]), Ok((vec![2, 0, 3], vec![])));
    assert_eq!(selection(&[], &[]), Ok((vec![], vec![0])));
}
#[test]
fn tensor_axis_projection() {
    let shape = [2, 3, 2, 2];
    let axes = vec![vec![0, 2, 3]];
    let free = groups(&shape, &axes).unwrap();
    assert_eq!(free, vec![1]);
    assert_eq!(project(&[1, 2, 1, 1], &free, &axes, false), Some(vec![2]));
    assert_eq!(project(&[1, 2, 1, 1], &free, &axes, true), Some(vec![2, 1]));
    assert_eq!(project(&[1, 2, 0, 1], &free, &axes, true), None);
    assert_eq!(permutation(&shape, &[3, 1, 0, 2]), Ok(vec![2, 3, 2, 2]));
    assert!(permutation(&shape, &[0, 1, 2, 2]).is_err());
    assert!(groups(&shape, &[vec![0, 2], vec![2, 3]]).is_err());
}
