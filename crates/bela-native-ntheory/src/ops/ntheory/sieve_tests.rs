use super::py_slice;

#[test]
fn slices() {
    let xs = [2, 3, 5, 7, 11];
    assert_eq!(py_slice(&xs, 0, 3, 1), [2, 3, 5]);
    assert_eq!(py_slice(&xs, 1, 10, 2), [3, 7]);
    assert_eq!(py_slice(&xs, 4, 0, -1), [11, 7, 5, 3]);
    assert_eq!(py_slice(&xs, -2, 5, 1), [7, 11]);
}
