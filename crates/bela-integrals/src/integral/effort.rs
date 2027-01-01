//! Integrals with the highest effort: the same methods with far higher limits.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::IntegralHints;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};

/// How many times as much work each limit allows.
const TIMES: u32 = 30;

/// The integrals left in `e`.
fn open(e: &Expr) -> usize {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .filter(|n| matches!(n.node(), Node::Compound(Compound::Integral, _)))
        .count()
}

/// [`integral_doit`](IntegralContextInternal::integral_doit), and where that
/// leaves an integral, once more with the limits on work raised. The second
/// answer is given only if it leaves fewer integrals.
pub fn with_highest_effort(c: &Context, e: &Expr, hints: &IntegralHints) -> Result<Expr> {
    let usual = c.integral_doit(e, hints)?;
    let left = open(&usual);
    if left == 0 {
        return Ok(usual);
    }
    match bela_par::work::with_allowance(TIMES, || c.integral_doit(e, hints)) {
        Ok(found) if open(&found) < left => Ok(found),
        // The user stopped it.
        Err(e @ Error::Foreign(_)) => Err(e),
        Ok(_) => Ok(usual),
        Err(_) => {
            crate::clear_stale_errors();
            Ok(usual)
        }
    }
}
