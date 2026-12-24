//! The `_eval_is_<fact>` handlers of each class, ported from SymPy 1.14.
//!
//! [`handler`] returns `None` when the class has no handler for the fact,
//! and `Some(result)` (with `result` possibly unknown) when it has one.

// Branches are kept in the same shape as the SymPy code they port, so
// the two can be compared side by side.
#![allow(
    clippy::if_same_then_else,
    clippy::collapsible_if,
    clippy::collapsible_else_if
)]

mod hyperbolic;

use super::{Fact, ask, fuzzy_and, fuzzy_group, fuzzy_not, fuzzy_or, is_number};
use crate::build::num::Coeff;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sympy_args_iter;

type R = Option<Option<bool>>;

fn is(e: &Expr, f: Fact) -> Option<bool> {
    ask(e, f)
}

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

fn fl(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(false)
}

/// The answer of a rule that holds in one direction only: a proof of `known`
/// proves the fact, and nothing else follows.
fn only_if(known: bool) -> Option<bool> {
    known.then_some(true)
}

/// The fact `f` of a real `e`; of others only that it holds.
fn of_real(e: &Expr, f: Fact) -> Option<bool> {
    is(e, f).filter(|known| *known || t(e, Fact::ExtendedReal))
}

/// Whether `e` may be infinite, as far as its symbols say: one that is an
/// extended real number, not known to be finite. A symbol without such an
/// assumption stands for a finite number.
fn may_be_infinite(e: &Expr) -> bool {
    !t(e, Fact::Finite)
        && crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| {
                matches!(n.node(), Node::Symbol(_))
                    && t(n, Fact::ExtendedReal)
                    && is(n, Fact::Finite).is_none()
            })
}

pub(super) fn handler(e: &Expr, f: Fact) -> R {
    match e.node() {
        Node::Number(n) => number(n, f),
        Node::Special(_) | Node::Symbol(_) | Node::Str(_) => None,
        // `AssocOp`'s `_eval_is_commutative`: `_fuzzy_group` of the arguments.
        Node::Add(_) | Node::Mul(_) if f == Fact::Commutative => Some(if e.maybe_nc() {
            super::commutative(e).1
        } else {
            Some(true)
        }),
        // Pow has no commutativity handler.
        Node::Pow(_) if f == Fact::Commutative => None,
        Node::Add(_) => add(e, f),
        Node::Mul(_) => mul(e, f),
        Node::Pow(_) => pow(e, f),
        Node::Func(..) if f == Fact::Commutative => Some(super::commutative(e).1),
        Node::Func(func, args) => function(e, *func, args, f),
        // A user function's `_eval_is_<fact>`; undefined functions have none.
        // A subclass of a built-in function: else its base's facts.
        Node::Apply(h, args) => h.def().map(|d| {
            d.fact(args, f).or_else(|| {
                let base = e.context().as_base(e)?;
                ask(&base, f)
            })
        }),
        Node::Compound(k, _) if k.has_limits() => {
            crate::build::concrete::limits_fact(e, f).or_else(|| match f {
                // Expr._eval_is_extended_positive / negative
                Fact::ExtendedPositive => Some(positive_negative(e, true)),
                Fact::ExtendedNegative => Some(positive_negative(e, false)),
                _ => None,
            })
        }
        // AccumulationBounds._eval_is_real
        Node::Compound(crate::expr::Compound::AccumBounds, a) => match f {
            Fact::Real => Some((t(&a[0], Fact::Real) && t(&a[1], Fact::Real)).then_some(true)),
            _ => None,
        },
        // CRootOf._eval_is_real and _eval_is_imaginary
        Node::Compound(crate::expr::Compound::CRootOf, _) => match f {
            Fact::Real => Some(
                crate::ext::polys::polys()
                    .crootof_is_real(&e.context(), e)
                    .ok(),
            ),
            Fact::Imaginary => Some(
                crate::ext::polys::polys()
                    .crootof_is_imaginary(&e.context(), e)
                    .ok(),
            ),
            // CRootOf inherits Expr's numeric sign handlers. Monotonic
            // polynomial proofs need these facts about derivative roots.
            Fact::ExtendedPositive => Some(positive_negative(e, true)),
            Fact::ExtendedNegative => Some(positive_negative(e, false)),
            _ => None,
        },
        Node::Compound(crate::Compound::Ext(h), _) => crate::ext::family(h.family).fact(e, f),
        Node::Compound(..) => None,
        // A user class's `_eval_is_<fact>`.
        Node::Opaque(c, _) => {
            if c.has_fact_hook(f) {
                Some(c.def().fact(e, f))
            } else {
                crate::opaque::native_assoc(e).map(|native| ask(&native, f))
            }
        }
    }
}

mod addition;
mod function_combinators;
mod functions;
mod multiplication;
mod numbers;
mod powers;
mod sign_probe;
pub(super) mod trigonometric;

use addition::add;
use function_combinators::minmax;
use function_combinators::piecewise;
use functions::function;
use multiplication::mul;
use numbers::number;
use powers::pow;
pub(crate) use sign_probe::clear_memo;
use sign_probe::positive_negative;
use trigonometric::asin_real;
use trigonometric::cot_regular;
use trigonometric::py_and;
use trigonometric::reciprocal_of;
use trigonometric::tan_regular;
use trigonometric::trig_algebraic;
