use super::op_native_function_support::{apply, context, parse};

fn derivative(name: &str, want: &str) {
    let c = context();
    let x = c.symbol("x");
    let f = apply(name, std::slice::from_ref(&x));
    assert_eq!(c.derivative_once(&f, &x).unwrap().unwrap(), parse(want));
}

#[test]
fn test_native_erf() {
    derivative("erf", "2*exp(-x**2)/sqrt(pi)");
}

#[test]
fn test_native_ei() {
    derivative("Ei", "exp(x)/x");
}

#[test]
fn test_native_sine_integral() {
    derivative("Si", "sin(x)/x");
}

#[test]
fn test_native_ci() {
    derivative("Ci", "cos(x)/x");
}

#[test]
fn test_native_li() {
    derivative("li", "1/ln(x)");
}
