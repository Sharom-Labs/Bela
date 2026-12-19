//! One-branch Piecewise domain restrictions at the native boundary.

use bela_core::build::piecewise::pair;
use bela_core::hash::ExprMap;
use bela_core::{Compound, Context, Expr, Func, Node, Result, Special};

use super::scope::ask_all;

pub fn branch(expr: &Expr) -> Option<(&Expr, &Expr)> {
    if let Node::Func(Func::Piecewise, xs) = expr.node()
        && let [only] = xs.as_ref()
    {
        return pair(only);
    }
    None
}

/// Return explicit hole guards under arithmetic, not conditions inside a
/// general Piecewise. An unselected branch need not be defined.
pub fn defined_when(c: &Context, expr: &Expr) -> Result<Expr> {
    c.check_owned(expr)?;
    let mut todo = vec![expr];
    let mut guards = Vec::new();
    while let Some(e) = todo.pop() {
        if let Some((body, guard)) = branch(e) {
            guards.push(guard.clone());
            todo.push(body);
        } else if matches!(e.node(), Node::Compound(Compound::Ext(h), _)
            if matches!(h.family, bela_core::ext::families::VECTOR_CORE | bela_core::ext::families::NATIVE_MATRIX))
        {
            guards.extend(bela_vector_core::holes(c, e)?);
        } else if matches!(e.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) {
            todo.extend(e.args());
        }
    }
    c.and_or(true, guards)
}

pub fn without_holes(c: &Context, expr: &Expr) -> Result<Expr> {
    c.check_owned(expr)?;
    if let Some((body, _)) = branch(expr) {
        return without_holes(c, body);
    }
    if !matches!(expr.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) {
        return Ok(expr.clone());
    }
    let mut replacements = ExprMap::default();
    for child in expr.args() {
        let body = without_holes(c, child)?;
        if &body != child {
            replacements.insert(child.clone(), body);
        }
    }
    Ok(c.xreplace_one(expr, &replacements))
}

pub fn exclude_poles(
    c: &Context,
    expr: Expr,
    poles: Vec<Expr>,
    inherited: Option<Expr>,
) -> Result<Expr> {
    let mut guards = Vec::new();
    for pole in poles {
        let ne = c.relational(Compound::Unequality, &pole, &c.zero())?;
        guards.push(c.canonical_coeff(&ne)?);
    }
    guards.extend(inherited);
    let mut unknown = Vec::new();
    for guard in guards {
        match ask_all(c, std::slice::from_ref(&guard))? {
            Some(true) => (),
            Some(false) => return Ok(c.special(Special::NaN)),
            None => unknown.push(guard),
        }
    }
    if unknown.is_empty() {
        return Ok(expr);
    }
    let guard = c.and_or(true, unknown)?;
    Ok(c.piecewise(vec![(expr, guard)], true))
}
