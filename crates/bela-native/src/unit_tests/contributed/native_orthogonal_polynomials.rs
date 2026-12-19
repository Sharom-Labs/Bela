use super::op_native_function_support::{call, call_error, context, parse, try_apply};
use crate::Value;

fn degree(name: &str, n: i64) -> bela_core::Expr {
    let c = context();
    call(name, &[c.symbol("x")], &[("degree", c.integer(n))]).unwrap()
}

#[test]
fn test_native_chebyshev_first_kind() {
    assert_eq!(degree("chebyshev_first_kind", 3), parse("4*x**3 - 3*x"));
    let c = context();
    let message = call_error("chebyshev_first_kind", &[c.integer(3), c.symbol("x")], &[]);
    assert!(message.contains("degree=n"), "{message}");
}

#[test]
fn test_native_chebyshev_second_kind() {
    assert_eq!(degree("chebyshev_second_kind", 2), parse("4*x**2 - 1"));
}

#[test]
fn test_native_hermite_physicists() {
    // The physicists' convention of the native API design.
    assert_eq!(degree("hermite_physicists", 2), parse("4*x**2 - 2"));
    let c = context();
    let message = call_error("hermite_physicists", &[c.symbol("x")], &[]);
    assert!(
        message.contains("'degree'") && message.contains("hermite_physicists(x, degree=n)"),
        "{message}"
    );
}

#[test]
fn test_native_hermite_probabilists() {
    assert_eq!(degree("hermite_probabilists", 2), parse("x**2 - 1"));
}

#[test]
fn test_native_associated_legendre() {
    let c = context();
    let p = |l: i64, m: i64, phase| {
        try_apply(
            "associated_legendre",
            &[c.symbol("x")],
            &[
                ("degree", Value::Expr(c.integer(l))),
                ("order", Value::Expr(c.integer(m))),
                ("condon_shortley_phase", Value::Bool(phase)),
            ],
        )
        .unwrap()
    };
    // The Condon-Shortley phase (-1)**m is included.
    assert_eq!(p(1, 1, true), parse("-sqrt(1 - x**2)"));
    assert_eq!(p(2, 1, true), parse("-3*x*sqrt(1 - x**2)"));
    assert_eq!(p(1, 1, false), parse("sqrt(1 - x**2)"));
    assert_eq!(p(2, 0, true), parse("3*x**2/2 - 1/2"));
}
