use super::*;
use crate::expr::Context;
use proptest::prelude::*;

/// `sum(k * s**a * c**b * x**d)` with `s, c = f(u), g(u)`.
fn poly(c: &Context, s: &Expr, co: &Expr, x: &Expr, terms: &[(i64, u32, u32, u32)]) -> Expr {
    let mut out = vec![];
    for &(k, a, b, d) in terms {
        out.push(c.mul_(vec![
            c.int(k),
            c.pow_(s, &c.int(a as i64)),
            c.pow_(co, &c.int(b as i64)),
            c.pow_(x, &c.int(d as i64)),
        ]));
    }
    c.add_(out)
}

fn atoms(c: &Context, hyperbolic: bool) -> (Expr, Expr, Expr, Expr) {
    let x = c.symbol("x");
    let u = c.add_(vec![c.symbol("t"), c.int(1)]);
    let (f, g) = if hyperbolic {
        (Func::Sinh, Func::Cosh)
    } else {
        (Func::Sin, Func::Cos)
    };
    let s = c.func(f, std::slice::from_ref(&u)).unwrap();
    let co = c.func(g, std::slice::from_ref(&u)).unwrap();
    // The relation as `relation = 0`.
    let relation = if hyperbolic {
        c.add_(vec![
            c.pow_(&co, &c.int(2)),
            c.neg_(&c.pow_(&s, &c.int(2))),
            c.int(-1),
        ])
    } else {
        c.add_(vec![
            c.pow_(&s, &c.int(2)),
            c.pow_(&co, &c.int(2)),
            c.int(-1),
        ])
    };
    (x, s, co, relation)
}

fn term() -> impl Strategy<Value = (i64, u32, u32, u32)> {
    (-3i64..=3, 0u32..4, 0u32..4, 0u32..3)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Any multiple of the relation is proved zero, and adding a nonzero
    /// polynomial of degree at most one in `sin` (a normal form) never is.
    #[test]
    fn zero_exactly_on_multiples_of_the_relation(
        q in prop::collection::vec(term(), 1..5),
        p in prop::collection::vec((-3i64..=3, 0u32..2, 0u32..4, 0u32..3), 0..4),
        hyperbolic in any::<bool>(),
    ) {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let (x, s, co, relation) = atoms(&c, hyperbolic);
        let multiple = c.expand(&c.mul_(vec![poly(&c, &s, &co, &x, &q), relation])).unwrap();
        prop_assert!(multiple.is_zero() || pythagorean_zero(&c, &multiple));
        // A normal form in the reduced function: degree < 2 in sin (or cosh).
        let reduced = if hyperbolic { &co } else { &s };
        let other = if hyperbolic { &s } else { &co };
        let normal = c.expand(&poly(&c, reduced, other, &x, &p)).unwrap();
        let sum = c.expand(&c.add_(vec![multiple, normal.clone()])).unwrap();
        prop_assert_eq!(pythagorean_zero(&c, &sum), normal.is_zero());
    }
}

#[test]
fn floats_count_by_their_exact_value() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, s, co, _) = atoms(&c, false);
    let s2 = c.pow_(&s, &c.int(2));
    let c2 = c.pow_(&co, &c.int(2));
    let tenth = c.float(0.1);
    let e = c.mul_(vec![
        tenth.clone(),
        x.clone(),
        c.add_(vec![s2.clone(), c2.clone(), c.int(-1)]),
    ]);
    assert!(pythagorean_zero(&c, &c.expand(&e).unwrap()));
    // 0.1 is not 1/10: the binary value differs, so this is not zero.
    let e = c.add_(vec![
        c.mul_(vec![tenth, s2.clone()]),
        c.mul_(vec![c.rational(1, 10).unwrap(), c2]),
        c.rational(-1, 10).unwrap(),
    ]);
    assert!(!pythagorean_zero(&c, &e));
}

#[test]
fn different_arguments_are_independent() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let e = c.add_(vec![
        c.pow_(
            &c.func(Func::Sin, std::slice::from_ref(&x)).unwrap(),
            &c.int(2),
        ),
        c.pow_(
            &c.func(Func::Cos, std::slice::from_ref(&y)).unwrap(),
            &c.int(2),
        ),
        c.int(-1),
    ]);
    assert!(!pythagorean_zero(&c, &e));
}
