// Stored reference values are mpmath's at x = 3/2, order 1.
use super::op_native_function_support::{assert_value, call, call_error, context, parse};

fn at(name: &str, order: i64) -> bela_core::Expr {
    let c = context();
    let x = c.rational(3, 2).unwrap();
    call(name, &[x], &[("order", c.integer(order))]).unwrap()
}

#[test]
fn test_native_bessel_first_kind() {
    let c = context();
    // The order is required, and the main variable comes first: J_0(0) = 1,
    // J_1(0) = 0.
    assert_eq!(
        call("bessel_first_kind", &[c.zero()], &[("order", c.zero())]).unwrap(),
        c.one()
    );
    let one = [("order", c.one())];
    assert_eq!(
        call("bessel_first_kind", &[c.zero()], &one).unwrap(),
        c.zero()
    );
    assert_value(&at("bessel_first_kind", 1), (0.557_936_507_910_099_6, 0.0));
    let message = call_error("bessel_first_kind", &[c.one(), c.zero()], &[]);
    assert!(
        message.contains("bessel_first_kind(x, order=nu)"),
        "{message}"
    );
}

#[test]
fn test_native_bessel_second_kind() {
    assert_value(
        &at("bessel_second_kind", 1),
        (-0.412_308_626_973_911_3, 0.0),
    );
}

#[test]
fn test_native_modified_bessel_first_kind() {
    let c = context();
    assert_eq!(
        call(
            "modified_bessel_first_kind",
            &[c.zero()],
            &[("order", c.zero())]
        )
        .unwrap(),
        c.one()
    );
    assert_value(
        &at("modified_bessel_first_kind", 1),
        (0.981_666_428_577_907_6, 0.0),
    );
}

#[test]
fn test_native_modified_bessel_second_kind() {
    assert_value(
        &at("modified_bessel_second_kind", 1),
        (0.277_387_800_456_843_8, 0.0),
    );
}

#[test]
fn test_native_hankel_first_kind() {
    // H1 = J + iY.
    assert_value(
        &at("hankel_first_kind", 1),
        (0.557_936_507_910_099_6, -0.412_308_626_973_911_3),
    );
}

#[test]
fn test_native_hankel_second_kind() {
    // H2 = J - iY.
    assert_value(
        &at("hankel_second_kind", 1),
        (0.557_936_507_910_099_6, 0.412_308_626_973_911_3),
    );
}

#[test]
fn test_native_spherical_bessel_first_kind() {
    let c = context();
    let j0 = call(
        "spherical_bessel_first_kind",
        &[c.symbol("x")],
        &[("order", c.zero())],
    )
    .unwrap();
    assert_eq!(c.expand_func(&j0, true).unwrap(), parse("sin(x)/x"));
}

#[test]
fn test_native_spherical_bessel_second_kind() {
    let c = context();
    let y0 = call(
        "spherical_bessel_second_kind",
        &[c.symbol("x")],
        &[("order", c.zero())],
    )
    .unwrap();
    assert_eq!(c.expand_func(&y0, true).unwrap(), parse("-cos(x)/x"));
}

#[test]
fn test_native_airy_ai() {
    let c = context();
    let ai = |x| call("airy_ai", &[x], &[]).unwrap();
    assert_eq!(ai(c.zero()), parse("3**(1/3)/(3*gamma_function(2/3))"));
    assert_value(
        &ai(c.rational(3, 2).unwrap()),
        (0.071_749_497_008_105_41, 0.0),
    );
}

#[test]
fn test_native_airy_bi() {
    let c = context();
    let bi = |x| call("airy_bi", &[x], &[]).unwrap();
    assert_eq!(bi(c.zero()), parse("3**(5/6)/(3*gamma_function(2/3))"));
    assert_value(&bi(c.rational(3, 2).unwrap()), (1.878_941_503_747_895, 0.0));
}
