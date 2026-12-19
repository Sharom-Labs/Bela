use super::op_native_function_support::{call, call_error, context, parse};

#[test]
fn test_native_polylog() {
    let c = context();
    let order = |s: i64| [("order", c.integer(s))];
    assert_eq!(
        call("polylog", &[c.one()], &order(2)).unwrap(),
        parse("pi**2/6")
    );
    let li1 = call("polylog", &[c.symbol("z")], &order(1)).unwrap();
    assert_eq!(c.expand_func(&li1, true).unwrap(), parse("-ln(1 - z)"));
    let message = call_error("polylog", &[c.integer(2), c.one()], &[]);
    assert!(message.contains("polylog(z, order=s)"), "{message}");
}

#[test]
fn test_native_lerch_transcendent() {
    let c = context();
    let z = c.symbol("z");
    // Phi(z, s, 1) = Li_s(z)/z.
    let phi = call(
        "lerch_transcendent",
        &[z.clone()],
        &[("s", c.integer(2)), ("a", c.one())],
    )
    .unwrap();
    let li = call("polylog", &[z.clone()], &[("order", c.integer(2))]).unwrap();
    assert_eq!(c.expand_func(&phi, true).unwrap(), c.div(&li, &z).unwrap());
    let message = call_error("lerch_transcendent", &[z], &[("s", c.one())]);
    assert!(message.contains("'a'"), "{message}");
}
