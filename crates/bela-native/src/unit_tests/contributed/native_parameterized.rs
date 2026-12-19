// The named parameters of the native special-function families.
use super::op_native_function_support::{assert_value, call, context, parse, rational};
use bela_core::Expr;

fn at(name: &str, x: Expr, keys: &[(&str, i64)]) -> Expr {
    let c = context();
    let keys = keys
        .iter()
        .map(|(key, n)| (*key, c.integer(*n)))
        .collect::<Vec<_>>();
    call(name, &[x], &keys).unwrap()
}

#[test]
fn test_native_rising_factorial() {
    let c = context();
    assert_eq!(
        call("rising_factorial", &[c.integer(5), c.integer(3)], &[]).unwrap(),
        c.integer(210)
    );
}

#[test]
fn test_native_falling_factorial() {
    let c = context();
    assert_eq!(
        call("falling_factorial", &[c.integer(5), c.integer(3)], &[]).unwrap(),
        c.integer(60)
    );
}

#[test]
fn test_native_legendre() {
    let c = context();
    assert_eq!(at("legendre", c.zero(), &[("degree", 2)]), rational(-1, 2));
}

#[test]
fn test_native_laguerre() {
    let c = context();
    // L_2^(2)(0) = binomial(4,2).
    assert_eq!(
        at("laguerre", c.zero(), &[("degree", 2), ("alpha", 2)]),
        c.integer(6)
    );
}

#[test]
fn test_native_gegenbauer() {
    let c = context();
    // C_2^2(0) = -2.
    assert_eq!(
        at("gegenbauer", c.zero(), &[("degree", 2), ("alpha", 2)]),
        c.integer(-2)
    );
}

#[test]
fn test_native_jacobi_polynomial() {
    let c = context();
    // P_2^(2,3)(1) = binomial(4,2), depending on alpha, not beta.
    assert_eq!(
        at(
            "jacobi_polynomial",
            c.one(),
            &[("degree", 2), ("alpha", 2), ("beta", 3)]
        ),
        c.integer(6)
    );
}

#[test]
fn test_native_polygamma() {
    let c = context();
    // The trigamma at 1 is the Basel sum.
    assert_value(
        &at("polygamma", c.one(), &[("order", 1)]),
        (std::f64::consts::PI.powi(2) / 6.0, 0.0),
    );
}

#[test]
fn test_native_generalized_exponential_integral() {
    let c = context();
    // E_0(x) = exp(-x)/x.
    assert_value(
        &at(
            "generalized_exponential_integral",
            c.integer(2),
            &[("order", 0)],
        ),
        ((-2.0_f64).exp() / 2.0, 0.0),
    );
}

#[test]
fn test_native_beta_incomplete() {
    // Integral of t*(1-t)**2 on [0, 1/2].
    assert_value(
        &at(
            "beta_incomplete",
            rational(1, 2),
            &[("alpha", 2), ("beta", 3)],
        ),
        (11.0 / 192.0, 0.0),
    );
}

#[test]
fn test_native_beta_incomplete_regularized() {
    // Same integral, divided by its value on [0, 1].
    assert_value(
        &at(
            "beta_incomplete_regularized",
            rational(1, 2),
            &[("alpha", 2), ("beta", 3)],
        ),
        (11.0 / 16.0, 0.0),
    );
}

#[test]
fn test_native_marcum_q() {
    let c = context();
    assert_eq!(
        at(
            "marcum_q",
            c.integer(2),
            &[("order", 1), ("noncentrality", 0)]
        ),
        parse("exp(-2)")
    );
}

#[test]
fn test_native_mathieu_c() {
    assert_eq!(
        at(
            "mathieu_c",
            rational(1, 4),
            &[("characteristic", 4), ("q", 0)]
        ),
        parse("cos(1/2)")
    );
}

#[test]
fn test_native_mathieu_s() {
    assert_eq!(
        at(
            "mathieu_s",
            rational(1, 4),
            &[("characteristic", 4), ("q", 0)]
        ),
        parse("sin(1/2)")
    );
}
