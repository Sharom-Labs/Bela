use super::op_native_function_support::agrees;

#[test]
fn test_native_sinh() {
    agrees("sinh", f64::sinh, (-3.0, 3.0));
}

#[test]
fn test_native_cosh() {
    agrees("cosh", f64::cosh, (-3.0, 3.0));
}

#[test]
fn test_native_tanh() {
    agrees("tanh", f64::tanh, (-3.0, 3.0));
}

#[test]
fn test_native_coth() {
    agrees("coth", |x| 1.0 / x.tanh(), (0.1, 3.0));
}

#[test]
fn test_native_sech() {
    agrees("sech", |x| 1.0 / x.cosh(), (-3.0, 3.0));
}

#[test]
fn test_native_csch() {
    agrees("csch", |x| 1.0 / x.sinh(), (0.1, 3.0));
}

#[test]
fn test_native_arcsinh() {
    agrees("arcsinh", f64::asinh, (-5.0, 5.0));
}

#[test]
fn test_native_arccosh() {
    agrees("arccosh", f64::acosh, (1.0, 5.0));
}

#[test]
fn test_native_arctanh() {
    agrees("arctanh", f64::atanh, (-1.0, 1.0));
}

#[test]
fn test_native_arccoth() {
    agrees("arccoth", |x| (1.0 / x).atanh(), (1.0, 5.0));
}

#[test]
fn test_native_arcsech() {
    agrees("arcsech", |x| (1.0 / x).acosh(), (0.0, 1.0));
}

#[test]
fn test_native_arccsch() {
    agrees("arccsch", |x| (1.0 / x).asinh(), (0.1, 5.0));
}
