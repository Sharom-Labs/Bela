// Stored reference values are mpmath's at amplitude 1/2, m = 1/4.
use super::op_native_function_support::{assert_value, call, call_error, context, parse};
use bela_core::Expr;

/// `name(args, modulus=k)` equals `name(args, parameter=k**2)`.
fn modulus_is_squared(name: &str, args: &[Expr]) {
    let c = context();
    let k = c.symbol("k");
    let k2 = c.pow(&k, &c.integer(2)).unwrap();
    assert_eq!(
        call(name, args, &[("modulus", k)]).unwrap(),
        call(name, args, &[("parameter", k2)]).unwrap()
    );
}

#[test]
fn test_native_elliptic_integral_first_kind() {
    let c = context();
    modulus_is_squared("elliptic_integral_first_kind", &[]);
    assert_eq!(
        call(
            "elliptic_integral_first_kind",
            &[],
            &[("parameter", c.zero())]
        )
        .unwrap(),
        parse("pi/2")
    );
    // K(m = 1/2) differs from K(k = 1/2).
    let half = c.rational(1, 2).unwrap();
    assert_ne!(
        call(
            "elliptic_integral_first_kind",
            &[],
            &[("parameter", half.clone())]
        )
        .unwrap(),
        call(
            "elliptic_integral_first_kind",
            &[],
            &[("modulus", half.clone())]
        )
        .unwrap()
    );
    let message = call_error("elliptic_integral_first_kind", &[], &[]);
    assert!(
        message.contains("exactly one of 'parameter' or 'modulus'") && message.contains("m = k**2"),
        "{message}"
    );
    let message = call_error("elliptic_integral_first_kind", &[half], &[]);
    assert!(message.contains("m = k**2"), "{message}");
}

#[test]
fn test_native_elliptic_f() {
    let c = context();
    let x = c.symbol("x");
    modulus_is_squared("elliptic_integral_first_kind", &[x.clone()]);
    assert_eq!(
        call(
            "elliptic_integral_first_kind",
            &[x],
            &[("modulus", c.zero())]
        )
        .unwrap(),
        c.symbol("x")
    );
    let (half, quarter) = (c.rational(1, 2).unwrap(), c.rational(1, 4).unwrap());
    let f = call(
        "elliptic_integral_first_kind",
        &[half.clone()],
        &[("parameter", quarter)],
    )
    .unwrap();
    assert_value(&f, (0.505_088_727_578_648_1, 0.0));
    let both = [("parameter", half.clone()), ("modulus", half)];
    let message = call_error("elliptic_integral_first_kind", &[c.one()], &both);
    assert!(
        message.contains("got 'parameter' and 'modulus'"),
        "{message}"
    );
}

#[test]
fn test_native_elliptic_integral_second_kind() {
    let c = context();
    let x = c.symbol("x");
    modulus_is_squared("elliptic_integral_second_kind", &[]);
    modulus_is_squared("elliptic_integral_second_kind", &[x.clone()]);
    assert_eq!(
        call(
            "elliptic_integral_second_kind",
            &[],
            &[("parameter", c.zero())]
        )
        .unwrap(),
        parse("pi/2")
    );
    assert_eq!(
        call(
            "elliptic_integral_second_kind",
            &[x.clone()],
            &[("modulus", c.zero())]
        )
        .unwrap(),
        x
    );
    let (half, quarter) = (c.rational(1, 2).unwrap(), c.rational(1, 4).unwrap());
    let incomplete = call(
        "elliptic_integral_second_kind",
        &[half],
        &[("parameter", quarter.clone())],
    )
    .unwrap();
    assert_value(&incomplete, (0.495_001_703_016_415_2, 0.0));
    let complete = call(
        "elliptic_integral_second_kind",
        &[],
        &[("parameter", quarter)],
    )
    .unwrap();
    assert_value(&complete, (1.467_462_209_339_427_2, 0.0));
}

#[test]
fn test_native_elliptic_integral_third_kind() {
    let c = context();
    // n=0 removes the characteristic factor; at m=0 the integrand is 1.
    let keywords = [("parameter", c.zero()), ("characteristic", c.zero())];
    assert_eq!(
        call("elliptic_integral_third_kind", &[], &keywords).unwrap(),
        parse("pi/2")
    );
    assert_eq!(
        call("elliptic_integral_third_kind", &[c.one()], &keywords).unwrap(),
        c.one()
    );
}

fn jacobi_value(name: &str, want: f64) {
    let c = context();
    // Stored mpmath values at x=13, m=5/16, past one full period of sn/cn.
    let expr = call(
        name,
        &[c.integer(13)],
        &[("parameter", c.rational(5, 16).unwrap())],
    )
    .unwrap();
    assert_value(&expr, (want, 0.0));
}

#[test]
fn test_native_jacobi_sn() {
    jacobi_value("jacobi_sn", -0.681_029_119_800_535_5);
}

#[test]
fn test_native_jacobi_cn() {
    jacobi_value("jacobi_cn", 0.732_256_333_522_427);
}

#[test]
fn test_native_jacobi_dn() {
    jacobi_value("jacobi_dn", 0.924_695_784_093_292_3);
}

#[test]
fn test_native_jacobi_amplitude() {
    jacobi_value("jacobi_amplitude", 11.817_203_487_319_936);
}
