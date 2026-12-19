use super::op_native_function_support::{call, call_error, context, parse};

#[test]
fn test_native_gamma_lower() {
    let c = context();
    let x = c.symbol("x");
    // The main variable first and s by keyword.
    let lower = call("gamma_lower", &[x.clone()], &[("s", c.one())]).unwrap();
    assert_eq!(lower, parse("1 - exp(-x)"));
    let message = call_error("gamma_lower", &[c.one(), x], &[]);
    assert!(message.contains("gamma_lower(x, s=a)"), "{message}");
}

#[test]
fn test_native_gamma_upper() {
    let c = context();
    let upper = call("gamma_upper", &[c.symbol("x")], &[("s", c.one())]).unwrap();
    assert_eq!(upper, parse("exp(-x)"));
}

#[test]
fn test_native_log_gamma() {
    let c = context();
    assert_eq!(call("log_gamma", &[c.integer(1)], &[]).unwrap(), c.zero());
    assert_eq!(
        call("log_gamma", &[c.integer(4)], &[]).unwrap(),
        parse("ln(6)")
    );
}

#[test]
fn test_native_double_factorial() {
    let c = context();
    let double_factorial = |n| call("double_factorial", &[c.integer(n)], &[]).unwrap();
    assert_eq!(double_factorial(7), c.integer(105));
    assert_eq!(double_factorial(8), c.integer(384));
}
