//! Values that a finite or convergent sum can't have.
use crate::expr::{Expr, Func, Node, Special};

fn any(e: &Expr, pred: impl FnMut(&Expr) -> bool) -> bool {
    crate::traverse::any_post_order(std::slice::from_ref(e), pred)
}

/// Whether `e` has `zoo` or `nan` in it.
pub(super) fn undefined(e: &Expr) -> bool {
    any(e, |n| {
        matches!(
            n.node(),
            Node::Special(Special::ComplexInfinity | Special::NaN)
        )
    })
}

/// Whether `e` has an infinite or undefined part: one of `oo`, `-oo`,
/// `zoo` and `nan`, or `lerchphi(1, s, a)` with `s <= 1`, which diverges.
pub(super) fn divergent_value(e: &Expr) -> bool {
    if crate::calculus::accumbounds::is_accum(e) {
        return false;
    }
    any(e, |n| match n.node() {
        Node::Special(
            Special::ComplexInfinity | Special::NaN | Special::Infinity | Special::NegativeInfinity,
        ) => true,
        Node::Func(Func::Lerchphi, a) => {
            a[0].is_one()
                && a[1]
                    .as_number()
                    .and_then(|s| s.as_integer()?.to_i64())
                    .is_some_and(|s| s <= 1)
        }
        _ => false,
    })
}
