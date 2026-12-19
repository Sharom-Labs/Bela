use super::op_native_function_support::{apply, context, error, rational, try_apply};
use crate::Value;

#[test]
fn test_native_heaviside() {
    let c = context();
    let x = c.symbol("x");
    let step = apply("heaviside", &[x.clone()]);
    assert_eq!(c.subs(&step, &x, &c.integer(-2)).unwrap(), c.zero());
    assert_eq!(c.subs(&step, &x, &c.integer(2)).unwrap(), c.one());
    // Undefined at 0 without at_zero.
    assert_eq!(c.subs(&step, &x, &c.zero()).unwrap(), c.nan());
    let message = error("heaviside", &[c.zero()], &[]);
    assert!(message.contains("at_zero="), "{message}");
    for at_zero in [c.zero(), rational(1, 2), c.one()] {
        let keywords = [("at_zero", Value::Expr(at_zero.clone()))];
        assert_eq!(
            try_apply("heaviside", &[c.zero()], &keywords).unwrap(),
            at_zero
        );
    }
}

#[test]
fn test_native_dirac_delta() {
    let c = context();
    assert_eq!(apply("dirac_delta", &[c.integer(3)]), c.zero());
    let x = c.symbol("x");
    let derivative = c.diff1(&apply("heaviside", &[x.clone()]), &x).unwrap();
    assert_eq!(derivative, apply("dirac_delta", &[x]));
}
