//! Observed bottom-up traversal for report mode. It uses the same evaluating
//! constructor as the plain traversal, but records that construction as a
//! separate change after the child's rewrite rather than relying on replay
//! to silently do it again.

use bela_core::{Context, Expr, Node, Result, order::sympy_args};

use super::{Rewrite, replay};
use crate::Condition;

/// A selected local rule, with only the data that the rule actually matched.
pub struct LocalRewrite {
    pub rule: &'static str,
    pub replacement: Expr,
    pub bindings: Box<[(&'static str, Expr)]>,
    pub conditions: Box<[Condition]>,
}

pub fn replace_bottom_up(
    expression: &Expr,
    mut choose: impl FnMut(&Expr) -> Result<Option<LocalRewrite>>,
) -> Result<(Expr, Vec<Rewrite>)> {
    let mut rewrites = Vec::new();
    let result = visit(
        &expression.context(),
        expression,
        &mut Vec::new(),
        &mut rewrites,
        &mut choose,
    )?;
    Ok((result, rewrites))
}

fn visit(
    c: &Context,
    expression: &Expr,
    path: &mut Vec<usize>,
    rewrites: &mut Vec<Rewrite>,
    choose: &mut impl FnMut(&Expr) -> Result<Option<LocalRewrite>>,
) -> Result<Expr> {
    bela_core::recursion::nested(|| {
        let children = sympy_args(expression);
        let mut result = expression.clone();
        if !children.is_empty() {
            let first_rewrite = rewrites.len();
            let mut replaced = Vec::with_capacity(children.len());
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                let next = visit(c, child, path, rewrites, choose)?;
                path.pop();
                replaced.push(next);
            }
            if replaced != children {
                let raw = replay::rebuild(c, expression, replaced.clone());
                result = c.rebuild(expression.node(), replaced)?;
                let raw = match raw {
                    Ok(e) => e,
                    Err(bela_core::Error::Unsupported(_)) => {
                        // Some constructors expose arguments that cannot be
                        // installed verbatim. Record the whole constructor
                        // invocation at that boundary instead of inventing
                        // intermediate nodes that cannot be replayed.
                        rewrites.truncate(first_rewrite);
                        expression.clone()
                    }
                    Err(error) => return Err(error),
                };
                if raw != result {
                    rewrites.push(Rewrite {
                        rule: normalization_rule(&raw, &result),
                        position: path.clone().into_boxed_slice(),
                        bindings: Box::new([]),
                        before: raw,
                        after: result.clone(),
                        conditions: Box::new([]),
                    });
                }
            }
        }
        if let Some(local) = choose(&result)?.filter(|r| r.replacement != result) {
            rewrites.push(Rewrite {
                rule: local.rule,
                position: path.clone().into_boxed_slice(),
                bindings: local.bindings,
                before: result,
                after: local.replacement.clone(),
                conditions: local.conditions,
            });
            result = local.replacement;
        }
        Ok(result)
    })?
}

fn normalization_rule(before: &Expr, after: &Expr) -> &'static str {
    let layer = |e: &Expr| match e.node() {
        Node::Add(_) => Some(true),
        Node::Mul(_) => Some(false),
        _ => None,
    };
    if let Some(head) = layer(before) {
        let mut a = sympy_args(before);
        let mut b = sympy_args(after);
        if layer(after) == Some(head) && a.len() == b.len() {
            a.sort_unstable();
            b.sort_unstable();
            if a == b {
                return "normalize.order";
            }
        }
        if layer(after) == Some(head) && a.iter().any(|x| layer(x) == Some(head)) {
            let mut flat = Vec::new();
            for child in a {
                if layer(&child) == Some(head) {
                    flat.extend(sympy_args(&child));
                } else {
                    flat.push(child);
                }
            }
            flat.sort_unstable();
            b.sort_unstable();
            if flat == b {
                return "normalize.flatten";
            }
        }
        if matches!(after.node(), Node::Number(_))
            && before
                .args()
                .iter()
                .all(|x| matches!(x.node(), Node::Number(_)))
        {
            return "normalize.numbers";
        }
        return "normalize.combine_terms";
    }
    if matches!(before.node(), Node::Pow(_))
        && matches!(after.node(), Node::Number(_))
        && before
            .args()
            .iter()
            .all(|x| matches!(x.node(), Node::Number(_)))
    {
        return "normalize.numbers";
    }
    // Exact constructor evaluation is distinct from arithmetic flattening
    // and ordering (for example, cos(0) becomes 1).
    "normalize.constructor"
}
