use super::*;
use bela_core::{Compound, Context, assume::Fact};

#[test]
fn domain_guards_and_corruption_fail_closed() {
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let y = c.symbol_with("y", &[(Fact::Real, true)]).unwrap();
    let z = c.zero();
    let lt = |a: &Expr, b: &Expr| {
        c.logic_unevaluated(Compound::StrictLessThan, vec![a.clone(), b.clone()])
            .unwrap()
    };
    let le = |a: &Expr, b: &Expr| {
        c.logic_unevaluated(Compound::LessThan, vec![a.clone(), b.clone()])
            .unwrap()
    };
    let gap = lt(&x, &y);
    let positive = lt(&z, &x);
    let log = |a: &Expr| {
        c.func_unevaluated(Func::Log, std::slice::from_ref(a))
            .unwrap()
    };
    let power = |a: &Expr, p: &Expr| c.pow_unevaluated(a, p).unwrap();
    let sqrt = power(&x, &c.rational(1, 2).unwrap());
    let reciprocal = power(&x, &c.integer(-1));
    let frac = c.rational(2, 3).unwrap();
    assert!(ask(&lt(&log(&x), &log(&y)), std::slice::from_ref(&gap)).is_none());
    assert!(ask(&lt(&z, &sqrt), &[lt(&x, &z)]).is_none());
    assert!(ask(&lt(&z, &reciprocal), &[le(&z, &x)]).is_none());
    assert!(ask(&lt(&z, &power(&x, &frac)), &[lt(&x, &z)]).is_none());
    let mut cert = ask(&lt(&power(&x, &frac), &power(&y, &frac)), &[positive, gap]).unwrap();
    assert_eq!(cert.replay(), Some(true));
    let Trace::Order(proof) = &mut cert.0 else {
        panic!("order trace")
    };
    proof.leaves[0].1[0].1 = rational(-1);
    assert_eq!(cert.replay(), None);
}
