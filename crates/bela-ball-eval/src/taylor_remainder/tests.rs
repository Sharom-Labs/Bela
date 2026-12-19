use super::*;
use bela_core::Context;

#[test]
fn geometric_residual_is_enclosed_with_fixed_scale() {
    let c = Context::new();
    let x = c.symbol("x");
    let m = c.symbol("m");
    // 1/(1+x) - (1-x) = x²/(1+x). The held scale is not a second
    // expansion variable. At either end, evaluate the exact rational error.
    let f = c
        .pow(&c.add([c.one(), x.clone()]).unwrap(), &c.int_(-1))
        .unwrap();
    let r = c
        .mul([m.clone(), c.add([f, c.int_(-1), x.clone()]).unwrap()])
        .unwrap();
    let q = |n| Dyadic::new(n, -2).unwrap();
    let p = Precision::new(128).unwrap();
    let region = Ball::from_bounds(q((-1).into()), q(1.into())).unwrap();
    let bound = taylor_remainder(
        &r,
        &x,
        &region,
        &HashMap::from([(m, Ball::integer(2).unwrap())]),
        1,
        128,
    )
    .unwrap();
    let (lower, upper) = bound.bounds().unwrap();
    assert!(!lower.compare(&Dyadic::integer(0).unwrap()).unwrap().is_gt());
    for d in [6, 10] {
        let exact = Ball::rational(1.into(), d.into(), p).unwrap();
        assert!(!upper.compare(&exact.bounds().unwrap().1).unwrap().is_lt());
    }
    assert!(upper.compare(&Dyadic::integer(1).unwrap()).unwrap().is_lt());
}

#[test]
fn taylor_bound_does_not_cross_a_pole() {
    let c = Context::new();
    let x = c.symbol("x");
    let f = c.pow(&c.sub(&c.one(), &x).unwrap(), &c.int_(-1)).unwrap();
    let two = Ball::integer(2).unwrap();
    assert!(taylor_remainder(&f, &x, &two, &HashMap::new(), 1, 128).is_err());
}
