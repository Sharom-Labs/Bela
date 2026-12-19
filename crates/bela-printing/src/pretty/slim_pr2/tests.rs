use super::*;

#[test]
fn checked_layout_errors() {
    crate::test_support::install_subsystems();
    assert_eq!(
        next(&[]).unwrap_err(),
        Error::InvalidArgument("max() iterable argument is empty".into())
    );
    assert_eq!(
        stack(&[Arg::Str("line".into())]).unwrap_err(),
        Error::InvalidArgument("Length should be greater than 0".into())
    );
    assert_eq!(
        apply("sin", &[]).unwrap_err(),
        Error::Assertion("Simple function sin must have 1 argument".into())
    );
}
