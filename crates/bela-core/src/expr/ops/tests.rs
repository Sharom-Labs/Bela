use crate::Context;

#[test]
fn operators() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    assert_eq!(&x + &y, &y + &x);
    assert_eq!(&x - &x, c.zero());
    assert_eq!(&x * 2, 2 * &x);
    assert_eq!((&x * &x).to_string(), "x**2");
    assert_eq!((1 / &x).to_string(), "1/x");
    assert_eq!((-&x).sin().to_string(), "-sin(x)");
    assert_eq!(x.powi(3).to_string(), "x**3");
}

#[test]
#[should_panic(expected = "different contexts")]
fn mixing_contexts_panics() {
    let _ = Context::new().symbol("x") + Context::new().symbol("x");
}
