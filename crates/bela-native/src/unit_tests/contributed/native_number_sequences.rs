use super::op_native_function_support::{context, error, rational, try_apply};
use crate::Value;

#[test]
fn test_native_bernoulli() {
    let c = context();
    let b = |n: i64, convention: &str| {
        try_apply(
            "bernoulli",
            &[c.integer(n)],
            &[("convention", Value::str(convention))],
        )
        .unwrap()
    };
    // The conventions differ only in B1; case and synonyms do not matter.
    for minus in ["minus", "MINUS", "negative", "-"] {
        assert_eq!(b(1, minus), rational(-1, 2));
    }
    for plus in ["plus", "Plus", "positive", "+"] {
        assert_eq!(b(1, plus), rational(1, 2));
    }
    for n in [0, 2, 3, 4, 10] {
        assert_eq!(b(n, "minus"), b(n, "plus"));
    }
    assert_eq!(b(2, "minus"), rational(1, 6));
    let message = error(
        "bernoulli",
        &[c.one()],
        &[("convention", Value::str("minux"))],
    );
    for spelling in [
        "'minus'",
        "'negative'",
        "'-'",
        "'plus'",
        "'positive'",
        "'+'",
    ] {
        assert!(message.contains(spelling), "{message}");
    }
    let message = error("bernoulli", &[c.one()], &[]);
    assert!(message.contains("convention=\"minus\""), "{message}");
}
