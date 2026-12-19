//! Checked rewriting: whether a rewrite is an identity, from what the
//! engine knows plus the caller's facts (`given=`). A
//! conservative judgment: an exact trigonometric normal form over expressions
//! whose symbols are all finite, plus refutation by unequal exact numbers.
//! Callers may prove more through [`crate::Restrictions::prove`].

mod assumptions;
pub use assumptions::Assumptions;

use std::cmp::Ordering;

use bela_core::assume::{Fact, ask};
use bela_core::{Expr, Node, Number};
use bela_result_checkers::check_exact_simplify;

/// The outcome of a checked judgment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Proved,
    Refuted { left: Expr, right: Expr },
    Unknown,
}

/// An exact integer or rational.
fn exact_number(e: &Expr) -> Option<&Number> {
    e.as_number()
        .filter(|n| matches!(n, Number::Integer(_) | Number::Rational(_)))
}

/// Whether every symbol of `e` is finite and complex (under `assumptions`)
/// and every number exact: the domain where the exact normal form decides
/// equality without dropping poles.
fn total_domain(e: &Expr, assumptions: &Assumptions) -> bool {
    match e.node() {
        Node::Number(_) => exact_number(e).is_some(),
        Node::Symbol(s) => {
            s.custom_assumptions().is_empty()
                && s.subclass().is_none()
                && ask(assumptions.view(e), Fact::Finite) == Some(true)
                && ask(assumptions.view(e), Fact::Complex) == Some(true)
        }
        _ => e.args().iter().all(|arg| total_domain(arg, assumptions)),
    }
}

/// Whether `subject == rhs` is proved, refuted by unequal exact numbers, or
/// unknown.
pub fn judge(subject: &Expr, rhs: &Expr, assumptions: &Assumptions) -> Verdict {
    if subject == rhs
        || (total_domain(subject, assumptions)
            && total_domain(rhs, assumptions)
            && check_exact_simplify(subject, rhs))
    {
        return Verdict::Proved;
    }
    if let (Some(a), Some(b)) = (exact_number(subject), exact_number(rhs))
        && a.cmp_value(b) != Ordering::Equal
    {
        return Verdict::Refuted {
            left: subject.clone(),
            right: rhs.clone(),
        };
    }
    Verdict::Unknown
}
