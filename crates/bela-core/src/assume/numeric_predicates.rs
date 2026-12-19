use super::*;

/// Whether `e` has no free symbols (SymPy's `is_number`).
pub fn is_number(e: &Expr) -> bool {
    // Expr.is_number requires numeric arguments, not merely no free symbols.
    // Parameter tuples are Basic objects, so e.g. hyper((1,), (), 1) is
    // not a number and must not run Expr's numeric sign probes. Meijer G
    // explicitly overrides this property to use only free_symbols.
    if let crate::expr::Node::Func(f, args) = e.node() {
        if *f != crate::expr::Func::Meijerg && !args.iter().all(is_number) {
            return false;
        }
    }
    // RootSum inherits Expr.is_number in SymPy: its polynomial and generator
    // arguments are not numbers, even when all roots could be evaluated.
    // Do not mistake the internal bound-symbol flag for this public property.
    if let crate::expr::Node::Compound(crate::expr::Compound::RootSum, args) = e.node()
        && !args.iter().all(is_number)
    {
        return false;
    }
    e.is_constant()
        && !matches!(e.node(), crate::expr::Node::Compound(k, _)
            if k.is_boolean() || k.is_set() || matches!(k,
                crate::expr::Compound::AccumBounds | crate::expr::Compound::Tuple
                | crate::expr::Compound::TupleArg | crate::expr::Compound::ExprCondPair)
                || matches!(k, crate::expr::Compound::Ext(h)
                    if h.has(crate::ext::flags::NOT_EXPR | crate::ext::flags::BASIC))
                || (k.is_vector() && crate::vector_class::not_a_number(*k)))
        && !crate::matrix_node::is_matrix(e)
        && !matches!(e.node(), crate::expr::Node::Special(s) if s.is_boolean())
        // `Expr.is_number`: all the arguments are numbers, and an
        // AccumulationBounds is none; RootSum also keeps nonnumeric arguments.
        && !((e.has_accum() || e.has_pure())
            && matches!(
                e.node(),
                crate::expr::Node::Add(_)
                    | crate::expr::Node::Mul(_)
                    | crate::expr::Node::Pow(_)
                    | crate::expr::Node::Func(..)
            )
            && e.args().iter().any(|a| !is_number(a)))
}

/// [`is_number`] with SymPy's recursion through every argument: a nested
/// `Piecewise` (whose `ExprCondPair` arguments are not numbers) makes the
/// whole expression not a number. `is_number` itself only looks at a
/// function's direct arguments, which is enough on hot paths; this full
/// walk is for the checks whose answer decides what an evaluation returns
/// (`arg`, `atan2`), where accepting such a tree nests piecewise branches
/// into later conditions and their folding grows without bound.
pub fn is_number_deep(e: &Expr) -> bool {
    is_number(e)
        && !crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| {
                matches!(
                    n.node(),
                    crate::expr::Node::Func(crate::expr::Func::Piecewise, _)
                )
            })
}
