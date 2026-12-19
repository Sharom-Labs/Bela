// Each function agrees with the standard library on real points of its
// principal domain.
use super::op_native_function_support::{agrees, context, error, try_apply};
use crate::Value;

#[test]
fn test_native_sin() {
    agrees("sin", f64::sin, (-3.0, 3.0));
}

#[test]
fn test_native_cos() {
    agrees("cos", f64::cos, (-3.0, 3.0));
}

#[test]
fn test_native_tan() {
    agrees("tan", f64::tan, (-1.5, 1.5));
}

#[test]
fn test_native_cot() {
    agrees("cot", |x| 1.0 / x.tan(), (0.1, 3.0));
}

#[test]
fn test_native_sec() {
    agrees("sec", |x| 1.0 / x.cos(), (-1.5, 1.5));
}

#[test]
fn test_native_csc() {
    agrees("csc", |x| 1.0 / x.sin(), (0.1, 3.0));
}

#[test]
fn test_native_arcsin() {
    agrees("arcsin", f64::asin, (-1.0, 1.0));
}

#[test]
fn test_native_arccos() {
    agrees("arccos", f64::acos, (-1.0, 1.0));
}

#[test]
fn test_native_arctan() {
    agrees("arctan", f64::atan, (-5.0, 5.0));
}

#[test]
fn test_native_arccot() {
    agrees("arccot", |x| (1.0 / x).atan(), (0.1, 5.0));
}

#[test]
fn test_native_arcsec() {
    agrees("arcsec", |x| (1.0 / x).acos(), (1.0, 5.0));
}

#[test]
fn test_native_arccsc() {
    agrees("arccsc", |x| (1.0 / x).asin(), (1.0, 5.0));
}

#[test]
fn test_native_arctan2() {
    let c = context();
    let angle = |x: i64, y: i64| {
        let keywords = [
            ("x", Value::Expr(c.integer(x))),
            ("y", Value::Expr(c.integer(y))),
        ];
        try_apply("arctan2", &[], &keywords).unwrap()
    };
    let pi = c.pi();
    assert_eq!(angle(-1, 0), pi);
    assert_eq!(angle(0, 1), c.div(&pi, &c.integer(2)).unwrap());
    assert_eq!(angle(1, 1), c.div(&pi, &c.integer(4)).unwrap());
    let message = error("arctan2", &[c.one(), c.one()], &[]);
    assert!(message.contains("arctan2(x=..., y=...)"), "{message}");
}
