// Stored reference values are mpmath's at x = 3/2.
use super::op_native_function_support::{assert_value, call, context, parse};

/// The derivative of `name` at x, its value at infinity and at 3/2.
fn check(name: &str, derivative: &str, at_three_halves: f64) {
    let c = context();
    let x = c.symbol("x");
    let f = call(name, &[x.clone()], &[]).unwrap();
    // The normalized argument pi*x**2/2.
    assert_eq!(
        c.derivative_once(&f, &x).unwrap().unwrap(),
        parse(derivative)
    );
    assert_eq!(call(name, &[c.oo()], &[]).unwrap(), parse("1/2"));
    let value = call(name, &[c.rational(3, 2).unwrap()], &[]).unwrap();
    assert_value(&value, (at_three_halves, 0.0));
}

#[test]
fn test_native_fresnel_sine() {
    check("fresnel_sine", "sin(pi*x**2/2)", 0.697_504_960_082_093);
}

#[test]
fn test_native_fresnel_cosine() {
    check("fresnel_cosine", "cos(pi*x**2/2)", 0.445_261_176_039_821_5);
}
