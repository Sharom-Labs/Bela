//! DAG traversal. Every pass visits each distinct node once, using an explicit
//! stack, so cost is proportional to DAG size and deep expressions can't
//! overflow the call stack.

use std::collections::HashSet;

use crate::error::Result;
use crate::expr::{Expr, Node};
use crate::hash::{ExprMap, ExprSet, MixBuildHasher};

/// Distinct nodes reachable from `roots`, children before parents (one of
/// each set of equal nodes; see [`post_order_objects`]).
///
/// A node can equal one inside itself: `Subs(0*x, x, Subs(0*y, y, 0))` equals
/// its own point. So a node counts as seen only after its children, or the
/// inner one would be left out, though its parents come before the outer one.
pub fn post_order(roots: &[Expr]) -> Vec<Expr> {
    let mut out = Vec::new();
    let mut seen = ExprSet::default();
    // (node, whether its children have been pushed)
    let mut stack: Vec<(Expr, bool)> = roots.iter().rev().map(|r| (r.clone(), false)).collect();
    while let Some((e, expanded)) = stack.pop() {
        if expanded {
            if seen.insert(e.clone()) {
                out.push(e);
            }
            continue;
        }
        if seen.contains(&e) {
            continue;
        }
        stack.push((e.clone(), true));
        for a in e.args().iter().rev() {
            if !seen.contains(a) {
                stack.push((a.clone(), false));
            }
        }
    }
    out
}

/// Test distinct reachable nodes in exactly [`post_order`] order, stopping at
/// the first match. Borrow the work stack instead of cloning every reachable
/// expression into a complete output vector before testing any of them.
pub fn any_post_order(roots: &[Expr], mut predicate: impl FnMut(&Expr) -> bool) -> bool {
    let mut seen = ExprSet::default();
    let mut stack: Vec<(&Expr, bool)> = roots.iter().rev().map(|r| (r, false)).collect();
    while let Some((e, expanded)) = stack.pop() {
        if expanded {
            if seen.insert(e.clone()) && predicate(e) {
                return true;
            }
            continue;
        }
        if seen.contains(e) {
            continue;
        }
        stack.push((e, true));
        for a in e.args().iter().rev() {
            if !seen.contains(a) {
                stack.push((a, false));
            }
        }
    }
    false
}

/// `e.has(Float)` (SymPy's `e.atoms(Float)` being non-empty).
pub fn has_float(e: &Expr) -> bool {
    any_post_order(std::slice::from_ref(e), |x| {
        matches!(x.node(), Node::Number(crate::number::Number::Float(_)))
    })
}

/// Whether some subexpression of `e` satisfies `p`.
pub fn has_where(e: &Expr, p: impl Fn(&Expr) -> bool) -> bool {
    if e.args().is_empty() {
        p(e)
    } else {
        any_post_order(std::slice::from_ref(e), p)
    }
}

/// `e.atoms(...)` for the subexpressions satisfying `p`, distinct, in
/// traversal order.
pub fn atoms_where(e: &Expr, p: impl Fn(&Expr) -> bool) -> Vec<Expr> {
    let mut out: Vec<Expr> = vec![];
    for n in post_order(std::slice::from_ref(e)) {
        // post_order already emits one representative per equality class.
        if p(&n) {
            out.push(n);
        }
    }
    out
}

/// Distinct node objects reachable from `roots`, children before parents:
/// unlike [`post_order`], equal nodes that are different objects (symbols
/// with other given assumptions, and nodes with such symbols) each appear.
pub fn post_order_objects(roots: &[Expr]) -> Vec<Expr> {
    let mut out = Vec::new();
    let mut seen: HashSet<usize, MixBuildHasher> = HashSet::default();
    let mut stack: Vec<(Expr, bool)> = roots.iter().rev().map(|r| (r.clone(), false)).collect();
    while let Some((e, expanded)) = stack.pop() {
        if expanded {
            out.push(e);
            continue;
        }
        if !seen.insert(e.id()) {
            continue;
        }
        stack.push((e.clone(), true));
        for a in e.args().iter().rev() {
            if !seen.contains(&a.id()) {
                stack.push((a.clone(), false));
            }
        }
    }
    out
}

/// Bottom-up memoized transform: `f(node, mapped_args)` is called once per
/// distinct node, after its children. Returns the mapped value of each root.
pub fn try_map_post_order<T: Clone>(
    roots: &[Expr],
    mut f: impl FnMut(&Node, Vec<T>) -> Result<T>,
) -> Result<Vec<T>> {
    let mut memo: ExprMap<T> = ExprMap::default();
    for e in post_order(roots) {
        let args = e.args().iter().map(|a| memo[a].clone()).collect();
        let v = f(e.node(), args)?;
        memo.insert(e, v);
    }
    Ok(roots.iter().map(|r| memo[r].clone()).collect())
}

/// Number of parents of each node within the DAG reachable from `roots`
/// (each distinct edge counted once per argument position). Roots themselves
/// get one extra reference per occurrence in `roots`.
pub fn parent_counts(roots: &[Expr]) -> ExprMap<usize> {
    let mut counts: ExprMap<usize> = ExprMap::default();
    for e in post_order(roots) {
        counts.entry(e.clone()).or_insert(0);
        for a in e.args() {
            *counts.entry(a.clone()).or_insert(0) += 1;
        }
    }
    for r in roots {
        *counts.entry(r.clone()).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
#[path = "traverse/tests.rs"]
mod tests;

/// `e.has(x)`: structural containment.
pub fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

/// Whether a node of `e` satisfies `pred`.
pub fn has_node(e: &Expr, pred: impl Fn(&Expr) -> bool) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(pred)
}
