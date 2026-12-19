use super::*;
#[test]
fn default_layout_uses_original_real_sign_not_coerced_or_rounded_sign() {
    crate::test_support::install_subsystems();
    for (re, im, spec, want) in [
        (1.0, 2.0, "", "(1+2j)"),
        (1.0, 2.0, "#", "(1.+2.j)"),
        (1.0, 2.0, ".1", "(1+2j)"),
        (0.0, 2.0, "", "2j"),
        (-0.0, 2.0, "z", "(0+2j)"),
        (0.0, -0.0, "+z", "+0j"),
        (2.675, -0.0001, "z.2f", "2.67+0.00j"),
        (1.0, 2.0, ">12", "      (1+2j)"),
    ] {
        assert_eq!(format(Complex64::new(re, im), spec).unwrap(), want);
    }
}
#[test]
fn complex_specific_rejections_preserve_validation_order() {
    crate::test_support::install_subsystems();
    let n = Complex64::new(1.0, 2.0);
    for (spec, message) in [
        (
            "0>20f",
            "Zero padding is not allowed in complex format specifier",
        ),
        (
            "=20f",
            "'=' alignment flag is not allowed in complex format specifier",
        ),
        ("020.2147483648f", "precision too big"),
        (
            "=20%",
            "Unknown format code '%' for object of type 'complex'",
        ),
    ] {
        assert_eq!(
            format(n, spec).unwrap_err(),
            Error::InvalidArgument(message.into())
        );
    }
    assert_eq!(
        format(Complex64::new(f64::INFINITY, f64::NAN), ".2147483647E").unwrap(),
        "INF+NANj"
    );
    assert!(matches!(format(n, "n"), Err(Error::Unsupported(_))));
    assert!(matches!(format(n, ".10001f"), Err(Error::Unsupported(_))));
}
