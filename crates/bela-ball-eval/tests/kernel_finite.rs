//! The kernel's certified finiteness hook lets `1**e` answer 1 for a number
//! `e` without evaluating `Abs(e)`; it must never claim a number finite
//! that the assumptions know to be infinite, and never certify a value at a
//! pole or a logarithm of zero.

use proptest::prelude::*;
use bela_core::assume::{Fact, ask};
use bela_core::ext::certified_finite::certified_finite;
use bela_core::{Context, Expr, Func, Node, Special};

#[derive(Clone, Debug)]
enum Tree {
    Int(i64),
    Half(i64),
    I,
    Pi,
    E,
    Add(Box<Tree>, Box<Tree>),
    Mul(Box<Tree>, Box<Tree>),
    Pow(Box<Tree>, i64),
    Sqrt(Box<Tree>),
    Unary(Func, Box<Tree>),
}

fn tree() -> impl Strategy<Value = Tree> {
    let leaf = prop_oneof![
        (-3i64..4).prop_map(Tree::Int),
        (-3i64..4).prop_map(Tree::Half),
        Just(Tree::I),
        Just(Tree::Pi),
        Just(Tree::E),
    ];
    leaf.prop_recursive(3, 12, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| Tree::Add(a.into(), b.into())),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| Tree::Mul(a.into(), b.into())),
            (inner.clone(), -2i64..4).prop_map(|(a, n)| Tree::Pow(a.into(), n)),
            inner.clone().prop_map(|a| Tree::Sqrt(a.into())),
            (
                prop::sample::select(vec![Func::Log, Func::Exp, Func::Sin, Func::Cos, Func::Atan]),
                inner
            )
                .prop_map(|(f, a)| Tree::Unary(f, a.into())),
        ]
    })
}

fn build(c: &Context, t: &Tree) -> Expr {
    match t {
        Tree::Int(n) => c.integer(*n),
        Tree::Half(n) => c.rational(*n, 2).unwrap(),
        Tree::I => c.imaginary_unit(),
        Tree::Pi => c.special(Special::Pi),
        Tree::E => c.special(Special::E),
        Tree::Add(a, b) => c.add_(vec![build(c, a), build(c, b)]),
        Tree::Mul(a, b) => c.mul_(vec![build(c, a), build(c, b)]),
        Tree::Pow(a, n) => c.pow_(&build(c, a), &c.integer(*n)),
        Tree::Sqrt(a) => c.pow_(&build(c, a), &c.rational(1, 2).unwrap()),
        Tree::Unary(f, a) => c.func_(*f, vec![build(c, a)]),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// A certified number is never one the assumptions call infinite, so
    /// `1**e` is 1 by the certificate exactly when `abs(e).is_infinite`
    /// would not have made it nan.
    #[test]
    fn certified_numbers_are_not_infinite(t in tree()) {
        bela_ball_eval::install();
        let c = Context::new();
        let e = build(&c, &t);
        if certified_finite(&e) {
            prop_assert_ne!(ask(&e, Fact::Infinite), Some(true));
            let abs = c.func_(Func::Abs, vec![e.clone()]);
            prop_assert_ne!(ask(&abs, Fact::Infinite), Some(true));
            prop_assert_eq!(c.pow_(&c.integer(1), &e), c.integer(1));
        }
    }
}

#[test]
fn poles_and_logarithms_of_zero_are_never_certified() {
    bela_ball_eval::install();
    let c = Context::new();
    let one = c.integer(1);
    // cos(1)**2 + sin(1)**2 - 1 is zero, but not structurally.
    let square = |f: Func| c.pow_(&c.func_(f, vec![one.clone()]), &c.integer(2));
    let zero = c.intern(Node::Add(
        vec![square(Func::Cos), square(Func::Sin), c.integer(-1)].into_boxed_slice(),
    ));
    let log_zero = c.intern(Node::Func(Func::Log, vec![zero.clone()].into_boxed_slice()));
    let reciprocal = c.intern(Node::Pow([zero, c.integer(-1)]));
    for e in [
        log_zero,
        reciprocal,
        c.special(Special::ComplexInfinity),
        c.special(Special::Infinity),
    ] {
        assert!(!certified_finite(&e), "{e:?}");
    }
    // log(-1 + sqrt(1 - 2*I) + I) is finite: its argument is nonzero.
    let i = c.imaginary_unit();
    let root = c.pow_(
        &c.add_(vec![one.clone(), c.mul_(vec![c.integer(-2), i.clone()])]),
        &c.rational(1, 2).unwrap(),
    );
    let log = c.func_(Func::Log, vec![c.add_(vec![c.integer(-1), root, i])]);
    assert!(certified_finite(&log));
}
