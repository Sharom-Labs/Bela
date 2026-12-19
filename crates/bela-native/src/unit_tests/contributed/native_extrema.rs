use super::op_native_function_support::{apply, context, error};

#[test]
fn test_native_maximum() {
    let c = context();
    let values = [c.integer(3), c.integer(-1), c.integer(7)];
    assert_eq!(apply("maximum", &values), c.integer(7));
    let x = c.symbol("x");
    // Undecided order stays symbolic and keeps both candidates.
    let max = apply("maximum", &[x.clone(), c.one()]);
    assert_eq!(c.subs(&max, &x, &c.integer(5)).unwrap(), c.integer(5));
    assert_eq!(c.subs(&max, &x, &c.integer(-5)).unwrap(), c.one());
    assert!(error("maximum", &[], &[]).contains("at least one"));
}

#[test]
fn test_native_minimum() {
    let c = context();
    let values = [c.integer(3), c.integer(-1), c.integer(7)];
    assert_eq!(apply("minimum", &values), c.integer(-1));
    assert!(error("minimum", &[], &[]).contains("at least one"));
}
