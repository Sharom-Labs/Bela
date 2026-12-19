use super::*;

#[test]
fn checked_error_does_not_poison_the_printer_or_diagnostic_display() {
    let c = crate::Context::new();
    let x = c.symbol("x");
    let bad = c.raw_mul(vec![c.nan(), x.clone()]);
    let mut p = StrPrinter::new(StrSettings::default());
    assert!(matches!(
        p.print_checked_at(&bad, 0, false),
        Err(crate::Error::Type(message)) if message == "Invalid NaN comparison"
    ));
    assert_eq!(p.print_checked_at(&x, 0, false).unwrap(), "x");
    assert_eq!(p.print_at(&bad, 0, false), "nan*x");
    assert_eq!(format!("{bad}"), "nan*x");
}
