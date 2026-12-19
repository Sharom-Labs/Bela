//! The `_eval_is_<fact>` handlers of the number sequences: `None` where
//! the class has no handler for the fact.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask, fuzzy_not};
use crate::expr::{Context, Expr, Func};

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// The handler of `func(*args)` for `f`.
pub(crate) fn fact(c: &Context, func: Func, args: &[Expr], f: Fact) -> Option<Option<bool>> {
    let n = &args[0];
    let int_nonneg = || t(n, Fact::Integer) && t(n, Fact::Nonnegative);
    match func {
        Func::Genocchi => genocchi(c, args, f),
        Func::Andre => match f {
            Fact::Integer => Some(int_nonneg().then_some(true)),
            Fact::Positive => Some(t(n, Fact::Nonnegative).then_some(true)),
            _ => None,
        },
        Func::Partition => match f {
            Fact::Positive => Some(t(n, Fact::Nonnegative).then_some(true)),
            _ => None,
        },
        _ => None,
    }
}

/// `genocchi._eval_is_<fact>`.
fn genocchi(c: &Context, args: &[Expr], f: Fact) -> Option<Option<bool>> {
    if !matches!(
        f,
        Fact::Integer | Fact::Negative | Fact::Positive | Fact::Even | Fact::Odd | Fact::Prime
    ) {
        return None;
    }
    // `if len(self.args) > 1 and self.args[1] != 1: return`
    if args
        .get(1)
        .is_some_and(|x| !(x.is_one() && super::integer(x).is_some()))
    {
        return Some(None);
    }
    let n = &args[0];
    let minus = |k: i64| c.sub_(n, &c.int(k));
    let half = || c.div_(n, &c.int(2));
    if f == Fact::Prime {
        return Some(ask(&minus(8), Fact::Zero));
    }
    if !(t(n, Fact::Integer) && t(n, Fact::Nonnegative)) {
        return Some(None);
    }
    Some(match f {
        Fact::Integer => Some(true),
        Fact::Negative => {
            if t(n, Fact::Odd) {
                fuzzy_not(ask(&minus(1), Fact::Positive))
            } else {
                ask(&half(), Fact::Odd)
            }
        }
        Fact::Positive => {
            if t(n, Fact::Zero) || t(n, Fact::Odd) {
                Some(false)
            } else {
                ask(&half(), Fact::Even)
            }
        }
        Fact::Even => {
            if t(n, Fact::Even) {
                ask(n, Fact::Zero)
            } else {
                ask(&minus(1), Fact::Positive)
            }
        }
        _ => {
            if t(n, Fact::Even) {
                fuzzy_not(ask(n, Fact::Zero))
            } else {
                fuzzy_not(ask(&minus(1), Fact::Positive))
            }
        }
    })
}
