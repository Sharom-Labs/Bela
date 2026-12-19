use super::op_native_function_support::{apply, parse};

#[test]
fn test_native_lcm() {
    // Include each irreducible factor with the largest input multiplicity.
    assert_eq!(
        apply("lcm", &[parse("x*(y-1)"), parse("x*y**2")]),
        parse("x*y**3-x*y**2")
    );
}
