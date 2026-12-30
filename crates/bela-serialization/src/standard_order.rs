//! Which order mark an expression gets, and what a reader does with it.
//!
//! The engine sorts the arguments of some classes, and two objects with
//! another order are not equal. If its order ever changes, a reader has to
//! know which files to sort again, and which hold an order on purpose.
//! `Add` and `Mul` are sorted by the engine itself; this is for the others.

use bela_core::order::{ordered, sort_key};
use bela_core::{Compound, Expr, Func, Node, Number};

use crate::catalogue::{Class, Head, Order};

/// The most nodes, written out, that are sorted for one expression: sorting
/// looks at shared parts again and again.
const NODES: u64 = 1 << 10;

pub(crate) fn has_standard_order(class: &Class, e: &Expr, args: &[Expr]) -> bool {
    match class.order {
        Order::Given => false,
        Order::Standard => true,
        Order::Either => match class.head {
            Head::Add | Head::Mul => !e.is_ordered(),
            _ => sorted(class, args, &mut { NODES }).is_some_and(|sorted| sorted == args),
        },
    }
}

/// The arguments in the standard order of their class. `None` where that is
/// not known here, or not without much work: then the order that they have
/// is kept. Takes the nodes that it sorts from `left`.
pub(crate) fn sorted(class: &Class, args: &[Expr], left: &mut u64) -> Option<Vec<Expr>> {
    let first = match class.head {
        Head::Compound(Compound::Derivative) => {
            // The order of other variables depends on what is in them.
            if !args[1..].iter().all(|count| is_free(&count.args()[0])) {
                return None;
            }
            1
        }
        Head::Compound(Compound::And | Compound::Or | Compound::Xor | Compound::Equivalent)
        | Head::Func(Func::Max | Func::Min | Func::KroneckerDelta) => 0,
        _ => return None,
    };
    let limit = NODES.min(*left);
    let cost = size(&args[first..], limit)?;
    *left -= cost;
    let mut args = args.to_vec();
    match class.head {
        Head::Compound(Compound::Derivative) => {
            args[1..].sort_by_cached_key(|count| sort_key(&count.args()[0]));
        }
        // The range is not sorted.
        Head::Func(Func::KroneckerDelta) => args[..2].sort_by_cached_key(sort_key),
        _ => ordered(&mut args),
    }
    Some(args)
}

/// Whether any order of these variables means the same derivative.
fn is_free(variable: &Expr) -> bool {
    match variable.node() {
        Node::Symbol(_) => true,
        Node::Apply(function, _) => function.is_undefined(),
        _ => false,
    }
}

/// The nodes, written out, with long names and numbers counting more.
/// `None` above the limit, and for what is hard to compare.
fn size(args: &[Expr], limit: u64) -> Option<u64> {
    let mut size = 0;
    let mut stack: Vec<&Expr> = args.iter().collect();
    while let Some(e) = stack.pop() {
        size += match e.node() {
            Node::Number(Number::Integer(n)) => 1 + n.bit_length() / 512,
            Node::Number(Number::Rational(q)) => {
                1 + (q.numer().bit_length() + q.denom().bit_length()) / 512
            }
            // Comparing it with a fraction can write out its exponent.
            Node::Number(Number::Float(x)) => {
                let exponent: num_bigint::BigInt = x.mpf().exp.clone().into();
                let exponent = i64::try_from(exponent).ok()?.unsigned_abs();
                1 + (exponent + x.mpf().man.bits()) / 512
            }
            Node::Symbol(s) => 1 + s.name().len() as u64 / 64,
            Node::Str(s) => 1 + s.len() as u64 / 64,
            // Its comparison rewrites the body.
            Node::Compound(Compound::Subs, _) => return None,
            _ => 1,
        };
        if size > limit {
            return None;
        }
        stack.extend(e.args());
    }
    Some(size)
}
