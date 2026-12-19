//! Local construction rules for the native textbook integral functions.
use bela_core::{Context, Expr, Func, Node, Special};

pub(crate) fn evaluate(c: &Context, f: Func, x: &Expr) -> Option<Expr> {
    use Func::{Ci, Ei, Erf, LogIntegral, Si};
    use Special::{Infinity, NaN, NegativeInfinity};

    // Boundary values are independent of any assumptions about a symbol.
    if x.as_number().is_some_and(|n| n.is_zero()) {
        return Some(match f {
            Erf | Si | LogIntegral => c.zero(),
            Ei => c.neg_oo(),
            Ci => c.zoo(),
            _ => unreachable!(),
        });
    }
    if f == LogIntegral && x.is_one() {
        return Some(c.neg_oo());
    }
    match (f, x.node()) {
        (_, Node::Special(NaN)) => Some(c.nan()),
        (Erf, Node::Special(Infinity)) => Some(c.one()),
        (Erf, Node::Special(NegativeInfinity)) => Some(c.integer(-1)),
        (Ei | LogIntegral, Node::Special(Infinity)) => Some(c.oo()),
        (Ei, Node::Special(NegativeInfinity)) | (Ci, Node::Special(Infinity)) => Some(c.zero()),
        (Si, Node::Special(Infinity)) => Some(c.mul_(vec![c.half(), c.pi()])),
        (Si, Node::Special(NegativeInfinity)) => Some(c.neg_(&c.mul_(vec![c.half(), c.pi()]))),
        (Ci, Node::Special(NegativeInfinity)) => Some(c.mul_(vec![c.imaginary_unit(), c.pi()])),
        _ => None,
    }
}
