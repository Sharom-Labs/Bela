use super::*;

/// `(e.is_commutative, e._eval_is_commutative())` for an expression that
/// may not commute. A sum or product commutes only if all its arguments
/// do (`AssocOp`), and its handler is `_fuzzy_group` of theirs;
/// functions are `fuzzy_and` of their arguments, a `Derivative` or `Subs`
/// its expression's, and a power `b.is_commutative and e.is_commutative`
/// (with no handler).
pub(super) fn commutative(e: &Expr) -> (Option<bool>, Option<bool>) {
    use crate::expr::{Compound, Node};
    let args = e.args();
    let of = |a: &Expr| ask(a, Fact::Commutative);
    match e.node() {
        Node::Add(_) | Node::Mul(_) => {
            let values: Vec<_> = args.iter().map(of).collect();
            let slot = if e.assoc_evaluated() {
                // Add.flatten removes Order terms before classifying its
                // commutative/noncommutative parts, then appends them again.
                Some(args.iter().zip(&values).all(|(a, v)| {
                    matches!(e.node(), Node::Add(_))
                        && matches!(a.node(), Node::Compound(Compound::Order, _))
                        || *v == Some(true)
                }))
            } else {
                fuzzy_and(values.iter().copied())
            };
            let group = fuzzy_group(values.iter().copied(), false);
            (slot, group)
        }
        Node::Compound(Compound::Limit | Compound::Order, _) => (None, None),
        Node::Compound(Compound::Derivative | Compound::Subs, _) => {
            let v = of(&args[0]);
            (v, v)
        }
        Node::Pow([b, x]) => {
            // Python's `and`
            let v = match of(b) {
                Some(true) => of(x),
                v => v,
            };
            (v, None)
        }
        // `ExprCondPair.is_commutative` is its expression's.
        Node::Func(crate::expr::Func::Piecewise, _) => {
            let v = fuzzy_and(args.iter().map(|p| of(&p.args()[0])));
            (v, v)
        }
        // `MinMaxBase._eval_is_commutative`: `_torf` of the arguments.
        Node::Func(crate::expr::Func::Min | crate::expr::Func::Max, _) => {
            let vs: Vec<Option<bool>> = args.iter().map(of).collect();
            let v = if vs.iter().all(|v| *v == Some(true)) {
                Some(true)
            } else if vs.iter().all(|v| *v == Some(false)) {
                Some(false)
            } else {
                None
            };
            (v, v)
        }
        Node::Func(..) | Node::Apply(..) => {
            let v = fuzzy_and(args.iter().map(of));
            (v, v)
        }
        // `ExprWithLimits.__new__`: `obj.is_commutative =
        // function.is_commutative`.
        Node::Compound(k, _) if k.has_limits() => (of(&args[0]), None),
        _ => (fuzzy_and(args.iter().map(of)), None),
    }
}

/// Whether `e` is known to commute (`e.is_commutative` is True).
pub fn commutes(e: &Expr) -> bool {
    !e.maybe_nc() || ask(e, Fact::Commutative) == Some(true)
}
