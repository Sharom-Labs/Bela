use super::op_native_function_support::{apply, context};

#[test]
fn test_native_kronecker_delta() {
    let c = context();
    for (i, j) in [(1, 1), (1, 2), (3, 3), (4, 2)] {
        let delta = apply("kronecker_delta", &[c.integer(i), c.integer(j)]);
        assert_eq!(delta, c.integer(i64::from(i == j)));
    }
}

#[test]
fn test_native_levi_civita() {
    let c = context();
    let symbol = |indices: [i64; 3]| apply("levi_civita", &indices.map(|i| c.integer(i)));
    assert_eq!(symbol([1, 2, 3]), c.one());
    assert_eq!(symbol([2, 1, 3]), c.integer(-1));
    assert_eq!(symbol([3, 1, 2]), c.one());
    assert_eq!(symbol([1, 1, 2]), c.zero());
}
