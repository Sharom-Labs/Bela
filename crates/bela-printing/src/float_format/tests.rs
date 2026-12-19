use super::*;
#[test]
fn rounds_binary_values_and_uses_python_exponent_spelling() {
    crate::test_support::install_subsystems();
    for (n, spec, want) in [
        (2.675, ".2f", "2.67"),
        (1.0, ".1E", "1.0E+00"),
        (1.0, ".1", "1e+00"),
        (1e20, "#", "1.e+20"),
        (9.9995, ".3g", "10"),
        (0.0000999995, ".3g", "0.0001"),
        (1.1234567, ".7_f", "1.123_456_7"),
        (1234.125, "012,.3f", "0,001,234.125"),
    ] {
        assert_eq!(format(n, spec).unwrap(), want);
    }
}
#[test]
fn nonfinite_and_negative_zero_paths_keep_type_specific_rules() {
    crate::test_support::install_subsystems();
    assert_eq!(format(-0.0001, "z.2f").unwrap(), "0.00");
    assert_eq!(format(-0.0, "").unwrap(), "-0.0");
    assert_eq!(format(-f64::NAN, "+f").unwrap(), "+nan");
    assert_eq!(format(f64::INFINITY, ".2147483647E").unwrap(), "INF");
    assert_eq!(format(f64::MAX, "%").unwrap(), "inf%");
    assert!(matches!(
        format(1.0, ".2147483648f"),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(format(1.0, ".10001f"), Err(Error::Unsupported(_))));
    assert!(matches!(format(1.0, "n"), Err(Error::Unsupported(_))));
}
