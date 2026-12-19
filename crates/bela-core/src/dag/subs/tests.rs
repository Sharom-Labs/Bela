use super::*;
use crate::Context;

#[test]
fn replaces_and_recanonicalizes() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let e = (&x + &y).sin() * &x;
    let map: ExprMap<Expr> = [(y.clone(), -&x)].into_iter().collect();
    let r = xreplace(&[e], &map).unwrap();
    assert_eq!(r[0], c.zero().sin() * &x); // sin(x - x) * x == 0
    assert_eq!(r[0], c.zero());
}
