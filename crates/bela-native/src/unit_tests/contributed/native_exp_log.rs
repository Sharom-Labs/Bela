use super::op_native_function_support::{apply, context, error, try_apply};
use crate::Value;

#[test]
fn test_native_exp() {
    let c = context();
    let x = c.symbol("x");
    assert_eq!(apply("exp", &[apply("ln", &[x.clone()])]), x);
    assert_eq!(apply("exp", &[c.zero()]), c.one());
}

#[test]
fn test_native_ln() {
    let c = context();
    let two = c.integer(2);
    assert_eq!(apply("ln", &[apply("exp", &[two.clone()])]), two);
    assert_eq!(apply("ln", &[c.one()]), c.zero());
}

#[test]
fn test_native_log() {
    let c = context();
    let base = [("base", Value::Expr(c.integer(2)))];
    let log = |x: i64| try_apply("log", &[c.integer(x)], &base).unwrap();
    assert_eq!(log(8), c.integer(3));
    assert_eq!(log(1), c.zero());
    let message = error("log", &[c.integer(8)], &[]);
    assert!(
        message.contains("ln(x)") && message.contains("base="),
        "{message}"
    );
}

#[test]
fn test_native_lambert_w() {
    let c = context();
    let w = |x, branch: Option<i64>| {
        let keywords: Vec<_> = branch
            .map(|k| ("branch", Value::Expr(c.integer(k))))
            .into_iter()
            .collect();
        try_apply("lambert_w", &[x], &keywords).unwrap()
    };
    let e = c.func(bela_core::Func::Exp, &[c.one()]).unwrap();
    // W(x*exp(x)) = x on the branch through x: W_0(e) = 1, W_{-1}(-1/e) = -1.
    assert_eq!(w(e.clone(), None), c.one());
    assert_eq!(w(e, Some(0)), c.one());
    let minus_inv_e = c
        .neg(&c.func(bela_core::Func::Exp, &[c.integer(-1)]).unwrap())
        .unwrap();
    assert_eq!(w(minus_inv_e, Some(-1)), c.integer(-1));
    assert_eq!(w(c.zero(), None), c.zero());
    let message = error("lambert_w", &[c.one(), c.integer(-1)], &[]);
    assert!(message.contains("branch=k"), "{message}");
}
