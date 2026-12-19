use super::*;

// A zero-tailed, two-branch Piecewise with an integer cutoff at or below
// the lower limit has no tail to approximate. This includes the mass at
// zero of the sum of two independent nonnegative integer random variables.
pub(super) enum FiniteSupport<'a> {
    Empty,
    First(&'a Expr),
}

pub(super) fn singleton_sum_cutoff<'a>(
    expr: &'a Expr,
    index: &Expr,
    start: &Expr,
) -> Option<FiniteSupport<'a>> {
    use kernel::Compound;
    let Node::Symbol(symbol) = index.node() else {
        return None;
    };
    if symbol.subclass().is_some() || symbol.is_wild() || symbol.is_wild_function() {
        return None;
    }
    let Number::Integer(start) = start.as_number()? else {
        return None;
    };
    let Node::Func(Func::Piecewise, branches) = expr.node() else {
        return None;
    };
    let [head, tail] = &**branches else {
        return None;
    };
    if expr.needs_host() || expr.has_opaque() {
        return None;
    }
    let (first, condition) = kernel::build::piecewise::pair(head)?;
    let (tail, otherwise) = kernel::build::piecewise::pair(tail)?;
    if !matches!(tail.as_number(), Some(Number::Integer(z)) if z.is_zero())
        || !matches!(otherwise.node(), Node::Special(Special::True))
    {
        return None;
    }
    let Node::Compound(rel, args) = condition.node() else {
        return None;
    };
    let [lhs, rhs] = &**args else {
        return None;
    };
    let (cut, inclusive) = match rel {
        Compound::LessThan | Compound::StrictLessThan if lhs == index => {
            (rhs, *rel == Compound::LessThan)
        }
        Compound::GreaterThan | Compound::StrictGreaterThan if rhs == index => {
            (lhs, *rel == Compound::GreaterThan)
        }
        _ => return None,
    };
    let Number::Integer(cut) = cut.as_number()? else {
        return None;
    };
    let last = cut.to_big() - if inclusive { 0u8 } else { 1u8 };
    match last.cmp(&start.to_big()) {
        std::cmp::Ordering::Less => Some(FiniteSupport::Empty),
        std::cmp::Ordering::Equal => Some(FiniteSupport::First(first)),
        std::cmp::Ordering::Greater => None,
    }
}
