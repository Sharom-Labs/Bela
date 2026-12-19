//! The kernel's certified sign hook separates values at branch points that
//! a rounded evalf would land on (`acosh(1 + 10**-k)` evaluated as 0).

use proptest::prelude::*;
use bela_core::ext::certified_sign::{CertifiedSign, certified_sign};
use bela_core::{Context, Expr, Func, Integer, Node, Number};

fn unary(c: &Context, f: Func, x: Expr) -> Expr {
    c.intern(Node::Func(f, vec![x].into_boxed_slice()))
}
fn add(c: &Context, a: Expr, b: Expr) -> Expr {
    c.intern(Node::Add(vec![a, b].into_boxed_slice()))
}
fn tiny(c: &Context, k: u32, negative: bool) -> Expr {
    let numerator = Integer::from(if negative { -1 } else { 1 });
    let denominator = Integer::from_big(bela_ball_eval::Int::from(10).pow(k));
    c.intern(Node::Number(
        Number::rational(numerator, denominator).unwrap(),
    ))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn branch_point_signs_are_certified(k in 20u32..60) {
        bela_ball_eval::install();
        let c = Context::new();
        let one = c.integer(1);
        let above = add(&c, one.clone(), tiny(&c, k, false));
        let below = add(&c, one, tiny(&c, k, true));
        // acosh(1 + t) ~ sqrt(2t) > 0; atanh(1 - t) ~ log(2/t)/2 > 0.
        prop_assert_eq!(certified_sign(&unary(&c, Func::Acosh, above)), CertifiedSign::Positive);
        prop_assert_eq!(certified_sign(&unary(&c, Func::Atanh, below)), CertifiedSign::Positive);
    }
}

#[test]
fn exact_zero_is_never_certified() {
    bela_ball_eval::install();
    let c = Context::new();
    let zero = unary(&c, Func::Acosh, c.integer(1));
    assert_eq!(certified_sign(&zero), CertifiedSign::Unknown);
}

/// No precision encloses beta at a pole, so it is refused before any series
/// work instead of at every precision up to the cap; next to the pole the
/// sign is still certified.
#[test]
fn beta_at_a_pole_is_never_certified() {
    bela_ball_eval::install();
    let c = Context::new();
    let q = |n: i64, d: i64| {
        c.intern(Node::Number(
            Number::rational(Integer::from(n), Integer::from(d)).unwrap(),
        ))
    };
    let beta = |a: Expr, b: Expr| c.intern(Node::Func(Func::Beta, vec![a, b].into_boxed_slice()));
    for pole in [0, -1, -2] {
        let value = beta(q(1, 3), c.integer(pole));
        assert_eq!(certified_sign(&value), CertifiedSign::Unknown);
    }
    // gamma(1/3) > 0, gamma(-5/2) < 0 and gamma(-13/6) < 0.
    assert_eq!(
        certified_sign(&beta(q(1, 3), q(-5, 2))),
        CertifiedSign::Positive
    );
}
