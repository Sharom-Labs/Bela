//! Integrals with the highest effort: the same methods with far higher limits.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::IntegralHints;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};

/// How many times as much work each limit allows, up to
/// [`MOST_ALLOWED`](bela_par::work::MOST_ALLOWED).
const TIMES: u32 = 30;

/// The integrals left in `e`.
fn open(e: &Expr) -> usize {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .filter(|n| {
            matches!(
                n.node(),
                Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _)
            )
        })
        .count()
}

/// Whether `nan` or `zoo` occurs in `e`. An infinity can be the value of an
/// integral that diverges.
fn without_value(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| {
            matches!(
                n.node(),
                Node::Special(Special::NaN | Special::ComplexInfinity)
            )
        })
}

/// Whether the second answer `found` is better than the `usual` one.
fn is_better(found: &Expr, usual: &Expr) -> bool {
    open(found) < open(usual) && (!without_value(found) || without_value(usual))
}

/// Whether the user stopped the computation: by an exception of the host, or by
/// C's `bela_interrupt`.
pub(super) fn is_stop(e: &Error) -> bool {
    match e {
        Error::Foreign(_) => true,
        Error::Runtime(message) => *message == bela_core::par::INTERRUPTED_MSG,
        _ => false,
    }
}

/// [`integral_doit`](IntegralContextInternal::integral_doit), and where that
/// leaves an integral, once more with the limits on work raised. The second
/// answer is given only if it leaves fewer integrals and has a value.
pub fn with_highest_effort(c: &Context, e: &Expr, hints: &IntegralHints) -> Result<Expr> {
    let usual = c.integral_doit(e, hints)?;
    if open(&usual) == 0 {
        return Ok(usual);
    }
    match bela_par::work::with_allowance(TIMES, || c.integral_doit(e, hints)) {
        Ok(found) if is_better(&found, &usual) => Ok(found),
        Err(e) if is_stop(&e) => Err(e),
        Ok(_) => Ok(usual),
        Err(_) => {
            crate::clear_stale_errors();
            Ok(usual)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_without_a_value_is_not_better() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let usual = c.integral_indef(&x, &x).unwrap();
        assert_eq!(open(&usual), 1);
        assert!(is_better(&x, &usual));
        assert!(!is_better(&usual, &usual));
        assert!(!is_better(&c.nan(), &usual));
        assert!(!is_better(&c.zoo(), &usual));
        // The integral diverges.
        assert!(is_better(&c.oo(), &usual));
    }

    #[test]
    fn an_interrupt_from_c_is_not_a_failure() {
        assert!(is_stop(&Error::Runtime(
            bela_core::par::INTERRUPTED_MSG.into()
        )));
        assert!(!is_stop(&Error::Runtime("other".into())));
        assert!(!is_stop(&Error::NotImplemented("other".into())));
    }
}
