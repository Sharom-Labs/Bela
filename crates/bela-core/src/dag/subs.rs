//! Structural substitution.

use crate::build::binder::Replacements;
use crate::error::Result;
use crate::expr::{Expr, Node};
use crate::hash::ExprMap;
use crate::order::sympy_args;

/// What replaces what in a traversal.
trait Rule {
    fn get(&self, e: &Expr) -> Option<&Expr>;
    /// `e` with variables of its own node renamed, if its scope must be
    /// kept apart from the replacements.
    fn apart(&mut self, e: &Expr) -> Result<Option<Expr>>;
}

impl Rule for &ExprMap<Expr> {
    fn get(&self, e: &Expr) -> Option<&Expr> {
        ExprMap::get(self, e)
    }

    fn apart(&mut self, _e: &Expr) -> Result<Option<Expr>> {
        Ok(None)
    }
}

impl Rule for Replacements {
    fn get(&self, e: &Expr) -> Option<&Expr> {
        Replacements::get(self, e)
    }

    fn apart(&mut self, e: &Expr) -> Result<Option<Expr>> {
        Replacements::apart(self, e)
    }
}

/// Replace every occurrence of each key of `map` with its value, rebuilding
/// (and re-canonicalizing) the nodes above. Like SymPy's `xreplace`, keys
/// match structurally: replacing `x + y` does not touch `x + y + z`, and
/// replacing `x` renames the variable of `Integral(x, (x, 0, 1))`. Bound
/// variables are respected by `Context::replace_free` and `subs`.
pub fn xreplace(roots: &[Expr], map: &ExprMap<Expr>) -> Result<Vec<Expr>> {
    xreplace_(roots, map, false, true)
}

/// Structural replacement without evaluating rebuilt nodes, for renaming a
/// held formula without cancelling any of its original subexpressions.
pub fn xreplace_raw(roots: &[Expr], map: &ExprMap<Expr>) -> Result<Vec<Expr>> {
    xreplace_(roots, map, false, false)
}

/// [`xreplace`] called by the user (`expr.xreplace(rule)`): a function
/// class held as an argument raises, as SymPy calls its unbound
/// `cls._xreplace(rule)`.
pub fn xreplace_user(roots: &[Expr], map: &ExprMap<Expr>) -> Result<Vec<Expr>> {
    xreplace_(roots, map, true, true)
}

/// The free occurrences in `e` of the symbols `replacements` replaced.
pub(crate) fn replace_scoped(e: &Expr, replacements: Replacements, user: bool) -> Result<Expr> {
    let mut out = xreplace_(std::slice::from_ref(e), replacements, user, true)?;
    Ok(out.pop().expect("one root"))
}

fn xreplace_(roots: &[Expr], mut map: impl Rule, user: bool, evaluate: bool) -> Result<Vec<Expr>> {
    let Some(first) = roots.first() else {
        return Ok(Vec::new());
    };
    let ctx = first.context();
    // Memoize raw node identities, not semantic equality classes: two equal
    // Subs can retain distinct visible bound variables. Track changed flags
    // as Basic._xreplace does, including an explicitly equal replacement.
    let mut out: std::collections::HashMap<usize, (Expr, bool)> = Default::default();
    enum Frame {
        Visit(Expr),
        Rebuild(Expr, Vec<Expr>),
        /// The result of the first is that of the second, a renamed form.
        Renamed(Expr, Expr),
    }
    // `out` knows expressions by address: keep the renamed forms alive.
    let mut kept = Vec::new();
    let mut todo: Vec<Frame> = roots.iter().rev().cloned().map(Frame::Visit).collect();
    while let Some(frame) = todo.pop() {
        match frame {
            Frame::Visit(e) => {
                if out.contains_key(&e.id()) {
                    continue;
                }
                if user && crate::raw::as_function_class(&e).is_some() {
                    return Err(crate::Error::Type(
                        "Basic._xreplace() missing 1 required positional argument: 'rule'".into(),
                    ));
                }
                if let Some(r) = map.get(&e) {
                    // A replaced parent cuts off traversal of its children.
                    out.insert(e.id(), (r.clone(), true));
                } else if e.args().is_empty() {
                    out.insert(e.id(), (e, false));
                } else if let Some(renamed) = map.apart(&e)? {
                    kept.push(renamed.clone());
                    todo.push(Frame::Renamed(e, renamed.clone()));
                    todo.push(Frame::Visit(renamed));
                } else {
                    // Constructors consume public argument order. Inexact
                    // additions/multiplications are order-sensitive.
                    let args = if let Some(entries) = crate::matrix_node::entries(&e) {
                        kept.extend(entries.last().cloned());
                        entries
                    } else if matches!(e.node(), Node::Add(_) | Node::Mul(_)) {
                        sympy_args(&e)
                    } else {
                        e.args().to_vec()
                    };
                    todo.push(Frame::Rebuild(e, args.clone()));
                    todo.extend(args.into_iter().rev().map(Frame::Visit));
                }
            }
            Frame::Renamed(e, renamed) => {
                let result = out[&renamed.id()].0.clone();
                out.insert(e.id(), (result, true));
            }
            Frame::Rebuild(e, args) => {
                let changed = args.iter().any(|a| out[&a.id()].1);
                let new = if changed && crate::matrix_node::is_explicit(&e) {
                    let entries = args.iter().map(|a| out[&a.id()].0.clone()).collect();
                    crate::matrix_node::with_entries(&ctx, &e, entries)?
                } else if changed && !evaluate {
                    ctx.rebuild_raw(
                        e.node(),
                        args.iter().map(|a| out[&a.id()].0.clone()).collect(),
                    )
                } else if changed {
                    let pending = crate::build::func::eval_error_pending()
                        || crate::build::deferred_error_pending();
                    let args = args.iter().map(|a| out[&a.id()].0.clone()).collect();
                    let r = ctx.rebuild(e.node(), args)?;
                    if !pending {
                        if let Some(err) = crate::build::func::take_eval_error()
                            .or_else(crate::build::take_deferred_error)
                        {
                            return Err(err);
                        }
                    }
                    r
                } else {
                    e.clone()
                };
                out.insert(e.id(), (new, changed));
            }
        }
    }
    Ok(roots.iter().map(|r| out[&r.id()].0.clone()).collect())
}

#[cfg(test)]
#[path = "subs/tests.rs"]
mod tests;
