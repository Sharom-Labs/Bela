//! Fail-closed native rewrites. The SymPy rule table is permissive; only
//! use its identities here when their domains agree without side conditions.

use crate::hash::ExprMap;
use crate::{Context, Expr, Func, Node, Result};

use super::Target;

fn identity(source: Func, target: Func) -> bool {
    use Func::*;
    matches!(
        (source, target),
        (Sin | Cos | Sinh | Cosh, Exp) | (Sin, Cos) | (Cos, Sin)
    )
}

/// Convert every function occurrence, or report that no complete rewrite
/// could be established. Already-target expressions and algebraic structure
/// are not failures. Traversal handles shared subexpressions just once.
pub fn rewrite(c: &Context, root: &Expr, target: Func) -> Result<Option<Expr>> {
    c.check_owned(root)?;
    let mut rewritten = ExprMap::default();
    for e in crate::traverse::post_order(std::slice::from_ref(root)) {
        let arguments: Vec<_> = crate::order::sympy_args(&e)
            .into_iter()
            .map(|a| rewritten.get(&a).cloned().unwrap_or(a))
            .collect();
        let result = match e.node() {
            Node::Apply(..) | Node::Opaque(..) => return Ok(None),
            Node::Func(f, _) if *f != target && *f != Func::Piecewise => {
                if !identity(*f, target) {
                    return Ok(None);
                }
                let Some(hint) = Target::from_name(target.name()) else {
                    return Ok(None);
                };
                let Some(value) = c.rewrite_node(&e, &arguments, hint)? else {
                    return Ok(None);
                };
                value
            }
            _ if e.args() == arguments => e.clone(),
            // Only rebuild where a descendant changed. The unchanged
            // expression may deliberately have held children.
            _ => c.rebuild(e.node(), arguments)?,
        };
        rewritten.insert(e, result);
    }
    Ok(rewritten.remove(root))
}

#[cfg(test)]
mod tests;
