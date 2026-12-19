use super::*;
#[test]
fn unicode_precision_alignment_and_zero_fill_are_string_specific() {
    crate::test_support::install_subsystems();
    for (value, spec, want) in [
        ("a🙂\u{301}\0", ".2s", "a🙂"),
        ("ab", "05", "ab000"),
        ("ab", ">05", "000ab"),
        ("a🙂", "😀^5", "😀a🙂😀😀"),
        ("abc", ".2147483648s", "abc"),
        ("abc", "٠٥.٢s", "ab   "),
    ] {
        assert_eq!(format(value, spec).unwrap(), want);
    }
}
#[test]
fn validation_precedence_matches_builtin_string_not_numeric_formats() {
    crate::test_support::install_subsystems();
    for (spec, message) in [
        (
            "+z#=10q",
            "Invalid format specifier '+z#=10q' for object of type 'str'",
        ),
        ("+z#10q", "Unknown format code 'q' for object of type 'str'"),
        ("+z#10s", "Sign not allowed in string format specifier"),
        (" z#10s", "Space not allowed in string format specifier"),
        (
            "z#10s",
            "Negative zero coercion (z) not allowed in string format specifier",
        ),
        (
            "#10s",
            "Alternate form (#) not allowed in string format specifier",
        ),
        (
            "=10s",
            "'=' alignment not allowed in string format specifier",
        ),
    ] {
        assert_eq!(
            format("a", spec).unwrap_err(),
            Error::InvalidArgument(message.into())
        );
    }
}
