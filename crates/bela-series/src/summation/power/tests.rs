use super::*;
use crate::asymptotic::regime::Family;

#[test]
fn radius_uses_the_germ_not_just_the_retained_terms() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let f = c
        .div(
            &c.one(),
            &c.sub(&c.one(), &c.pow(&x, &c.int_(2)).unwrap()).unwrap(),
        )
        .unwrap();
    let g = c
        .func_r(Func::Exp, vec![c.pow(&x, &c.int_(2)).unwrap()])
        .unwrap();
    let cut = |e| {
        Family::new(&c, e, &x, &c.one())
            .unwrap()
            .expand(&c, 2)
            .unwrap()
    };
    let (f, g) = (cut(&f), cut(&g));
    assert_eq!(f.terms, g.terms);
    assert_eq!(f.radius(&c).unwrap(), c.one());
    assert_eq!(g.radius(&c).unwrap(), c.oo());
}

#[test]
fn euler_factorial_series_and_its_borel_transform_have_different_radii() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let k = c.symbol("k");
    let factorial = c.func_r(Func::Factorial, vec![k.clone()]).unwrap();
    let e = c.intern(Node::Compound(
        Compound::Sum,
        vec![
            c.mul([factorial, c.pow(&x, &k).unwrap()]).unwrap(),
            c.tuple_(vec![k, c.zero(), c.oo()]),
        ]
        .into(),
    ));
    let cut = Family::new(&c, &e, &x, &c.one())
        .unwrap()
        .expand(&c, 3)
        .unwrap();
    assert_eq!(cut.radius(&c).unwrap(), c.zero());
    let b = cut.borel(&c).unwrap();
    assert_eq!(
        b.terms,
        polynomial(&c, &[c.one(), c.one(), c.one(), c.one()], &x).unwrap()
    );
    assert_eq!(b.radius(&c).unwrap(), c.one());
}
