use super::op_native_function_support::{context, error, parse, try_apply};
use crate::Value;

#[test]
fn test_native_hypergeometric() {
    let c = context();
    let z = c.symbol("z");
    let list =
        |items: &[i64]| Value::List(items.iter().map(|&n| Value::Expr(c.integer(n))).collect());
    let f = |upper: &[i64], lower: &[i64]| {
        try_apply(
            "hypergeometric",
            &[z.clone()],
            &[("upper", list(upper)), ("lower", list(lower))],
        )
        .unwrap()
    };
    // A parameter in both lists cancels; 1F0(1;; z) = 1/(1 - z).
    assert_eq!(f(&[1, 3], &[3]), f(&[1], &[]));
    assert_eq!(c.hyperexpand(&f(&[1], &[])).unwrap(), parse("1/(1 - z)"));
    let message = error(
        "hypergeometric",
        &[z.clone()],
        &[("upper", Value::Expr(c.one())), ("lower", list(&[]))],
    );
    assert!(message.contains("upper must be a list"), "{message}");
    let message = error("hypergeometric", &[z], &[("upper", list(&[1]))]);
    assert!(message.contains("lower=[b1, ...]"), "{message}");
}

#[test]
fn test_native_meijer_g() {
    use super::op_native_function_support::assert_value;
    let c = context();
    let upper = Value::Tuple(vec![Value::List(vec![]), Value::List(vec![])]);
    // G^{1,0}_{0,1}(x | - ; 0) = exp(-x).
    let lower = Value::Tuple(vec![
        Value::List(vec![Value::Expr(c.zero())]),
        Value::List(vec![]),
    ]);
    let value = try_apply(
        "meijer_g",
        &[c.integer(2)],
        &[("upper", upper), ("lower", lower)],
    )
    .unwrap();
    assert_value(&value, ((-2.0_f64).exp(), 0.0));
}

#[test]
fn test_native_appell_f1() {
    use super::op_native_function_support::{assert_value, rational};
    let c = context();
    // F1(a; b1,b2; a; x,y) separates as (1-x)^-b1 * (1-y)^-b2.
    let value = try_apply(
        "appell_f1",
        &[rational(1, 2), rational(1, 4)],
        &[
            ("upper", Value::Expr(c.integer(3))),
            (
                "upper_per_variable",
                Value::Tuple(vec![Value::Expr(c.one()), Value::Expr(c.integer(2))]),
            ),
            ("lower", Value::Expr(c.integer(3))),
        ],
    )
    .unwrap();
    assert_value(&value, (32.0 / 9.0, 0.0));
}
