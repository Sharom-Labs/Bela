//! Input-definedness premises for scalar affine solve.
use crate::assume::{Fact, ask};
use crate::expr::{Compound, Expr, Func, Node};
use crate::{Context, Result};

/// A parameter-only denominator can narrow the input domain without changing
/// the answer there. Walk the original equation, before solve preprocessing
/// can cancel a denominator. Do not promote poles in the solve variable to
/// global premises: the normal candidate checks already deal with those.
/// This producer covers inverse powers and tangent poles in scalar affine equations.
pub fn affine_denominator_conditions(
    c: &Context,
    equation: &Expr,
    variable: &Expr,
    assumptions: &[Expr],
) -> Result<Vec<Expr>> {
    let residual = match equation.node() {
        Node::Compound(Compound::Equality, args) => match args.as_ref() {
            [lhs, rhs] => lhs - rhs,
            _ => return Ok(vec![]),
        },
        _ => equation.clone(),
    };
    if c.linear_coeffs(&residual, std::slice::from_ref(variable))
        .is_none()
    {
        return Ok(vec![]);
    }
    let mut conditions = vec![];
    let mut pending: Vec<_> = match equation.node() {
        Node::Compound(Compound::Equality, args) => args.iter().collect(),
        _ => vec![equation],
    };
    let mut seen = crate::hash::ExprSet::default();
    while let Some(expr) = pending.pop() {
        if !seen.insert(expr.clone()) {
            continue;
        }
        // Only walk strict arithmetic. A denominator inside Piecewise or
        // an unevaluated operator is not a global premise.
        if matches!(expr.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) {
            pending.extend(expr.args().iter().rev());
        }
        let denominator = match expr.node() {
            Node::Pow([base, power]) if ask(power, Fact::Negative) == Some(true) => base.clone(),
            Node::Func(Func::Tan, args) if args.len() == 1 => c.func(Func::Cos, args)?,
            _ => continue,
        };
        if !crate::traverse::has(&denominator, variable)
            && ask(&denominator, Fact::Commutative) == Some(true)
            && let Some(factor) = super::affine_zero_factor(c, &denominator, assumptions)?
        {
            let condition = c.relational(Compound::Unequality, &factor, &c.zero())?;
            if condition != c.boolean(true) && !conditions.contains(&condition) {
                conditions.push(condition);
            }
        }
    }
    Ok(conditions)
}
