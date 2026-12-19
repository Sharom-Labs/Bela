use super::*;
use crate::Context;

#[test]
fn evaluates_shared_dag() {
    let c = Context::new();
    let x = c.symbol("x");
    let mut e = x.clone();
    for _ in 0..100 {
        e = &e * &e - &e;
    }
    let v = evaluate(std::slice::from_ref(&e), &|_| Some(0.5)).unwrap()[0];
    assert!(v.is_finite());
    let simple = (&x * 2 + x.sin()).powi(2);
    let got = evaluate(&[simple], &|_| Some(0.3)).unwrap()[0];
    assert!((got - (0.6f64 + 0.3f64.sin()).powi(2)).abs() < 1e-15);
    assert!(evaluate(&[c.symbol("y")], &|s| (s.name() == "x").then_some(1.0)).is_err());
}

/// Values are found by symbol identity: namesakes with other assumptions
/// or a dummy index are distinct symbols.
#[test]
fn evaluate_at_keys_by_symbol_identity() {
    use crate::assume::Fact;
    let c = Context::new();
    let x = c.symbol("x");
    let xp = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let e = c.sub(&x, &xp).unwrap();
    let got = evaluate_at(
        std::slice::from_ref(&e),
        &[(x.clone(), 1.0), (xp.clone(), 5.0)],
    );
    assert_eq!(got.unwrap(), vec![-4.0]);
    assert!(evaluate_at(std::slice::from_ref(&e), &[(x.clone(), 1.0)]).is_err());
    assert!(
        evaluate_at(
            std::slice::from_ref(&e),
            &[(c.add([x.clone(), c.one()]).unwrap(), 1.0)]
        )
        .is_err()
    );
    let elsewhere = Context::new();
    let other = elsewhere.symbol("x");
    assert!(matches!(
        evaluate_at(std::slice::from_ref(&e), &[(other, 1.0)]),
        Err(Error::ContextMismatch)
    ));
}
