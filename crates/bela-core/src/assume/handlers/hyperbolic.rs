//! Checked comparisons in cosh's positive/nonnegative assumption handlers.

use super::{Fact, is};
use crate::expr::{Compound, Context, Expr, Special};
use crate::number::{Integer, Number};
use crate::traverse::{has, has_where};

fn compare(c: &Context, kind: Compound, a: &Expr, b: &Expr) -> Option<bool> {
    match c.relational(kind, a, b) {
        Ok(value) => match value.node() {
            crate::expr::Node::Special(Special::True) => Some(true),
            crate::expr::Node::Special(Special::False) => Some(false),
            _ => None,
        },
        Err(error) => {
            crate::build::defer_error(error);
            None
        }
    }
}

/// The remainder of `angle` by a multiple of pi, where something can be known
/// about it: of an angle with symbols, that takes a pi in it. Without one the
/// common divisor with the period, which can take long to find, says nothing.
pub(super) fn remainder(c: &Context, angle: &Expr, period: &Expr) -> Option<Expr> {
    let known = is(angle, Fact::Zero) == Some(true)
        || has(angle, &c.special(Special::Pi))
        || has_where(angle, |n| matches!(n.as_number(), Some(Number::Float(_))))
        || c.free_symbols(angle).is_empty();
    if known {
        c.mod_eval(angle, period)
    } else {
        None
    }
}

pub(super) fn cosh_sign(a: &Expr, fact: Fact) -> Option<bool> {
    let c = a.context();
    let pi = c.special(Special::Pi);
    let (x, y) = c.as_real_imag_full(a, true);
    let two_pi = c.mul_(vec![c.int(2), pi.clone()]);
    let ymod = remainder(&c, &y, &two_pi)?;
    let yzero = is(&ymod, Fact::Zero);
    if yzero == Some(true) {
        return Some(true);
    }
    let xzero = is(&x, Fact::Zero);
    if xzero == Some(false) {
        return yzero;
    }
    let half_pi = c.div_(&pi, &c.int(2));
    let three_half_pi = c.mul_(vec![c.rat(Integer::Small(3), Integer::Small(2)), pi]);
    let (lo, hi) = if fact == Fact::Positive {
        (Compound::StrictLessThan, Compound::StrictGreaterThan)
    } else {
        (Compound::LessThan, Compound::GreaterThan)
    };
    let answer =
        |lo, hi| super::fuzzy_or([yzero, super::fuzzy_and([xzero, super::fuzzy_or([lo, hi])])]);
    // These are Python relational constructors, not the three-valued
    // is_lt/is_le predicates. In particular they reject NaN arguments.
    let lo = compare(&c, lo, &ymod, &half_pi);
    // Each comparison evaluates `ymod` numerically, which can take long. When
    // the answer is the same whatever the second one gives (with `x` maybe
    // nonzero, a first one that isn't False leaves it undecided), the second
    // is not made: it compares the same `ymod` with another real constant,
    // so it doesn't raise where the first didn't.
    let undecided = [Some(true), Some(false), None].map(|hi| answer(lo, hi));
    if undecided.iter().all(|a| *a == undecided[0]) {
        return undecided[0];
    }
    let hi = compare(&c, hi, &ymod, &three_half_pi);
    answer(lo, hi)
}
