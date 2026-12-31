//! Definite integrals whose antiderivative has `Ei(exp_polar(I*pi)/x)`, whose
//! limit at 0 needs a sign that such a number doesn't have.
use crate::expr::{Compound, Context};

use super::IntegralHints;
use super::doit::IntegralDoitContext as _;

fn integral(limits: &str) -> String {
    crate::install();
    crate::test_support::install_subsystems();
    let c = Context::new();
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let limit = c
        .tuple(&limits.split(',').map(parse).collect::<Vec<_>>())
        .unwrap();
    let e = c
        .limits_new(Compound::Integral, &parse("exp(-1/x)"), &[limit], 1)
        .unwrap();
    c.integral_doit(&e, &IntegralHints::default())
        .unwrap()
        .to_string()
}

/// The rules that find `Ei(-1) + exp(-1)` from 0 to 1 are in a crate that isn't
/// installed here.
#[test]
fn vanishing_exponential_from_zero_has_no_error() {
    let value = integral("x,0,1");
    assert!(
        value == "Ei(-1) + exp(-1)" || value.starts_with("Integral("),
        "{value}"
    );
}

#[test]
fn growing_exponential_across_zero_has_no_error() {
    let value = integral("x,-1,1");
    assert!(value == "oo" || value.starts_with("Integral("), "{value}");
    let value = integral("x,-1,0");
    assert!(value == "oo" || value.starts_with("Integral("), "{value}");
}
