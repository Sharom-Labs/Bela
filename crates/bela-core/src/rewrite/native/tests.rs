use super::*;

#[test]
fn rewrite_is_all_or_nothing() {
    let c = Context::new();
    let x = c.symbol("x");
    let exp = c.func(Func::Exp, std::slice::from_ref(&x)).unwrap();
    assert_eq!(rewrite(&c, &exp, Func::Exp).unwrap(), Some(exp.clone()));
    let log = c.func(Func::Log, &[x]).unwrap();
    assert_eq!(
        rewrite(&c, &c.add_(vec![exp, log]), Func::Exp).unwrap(),
        None
    );
}
