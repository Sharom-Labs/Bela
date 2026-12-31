//! What one top-level differentiation remembers about the nodes it meets.
//!
//! A derivative of an expression with shared parts (`e = e + g(e)`, the
//! roots of a polynomial, a Jacobian's residuals) reaches each part along
//! many paths. Everything here is keyed by node, lives only as long as
//! the outermost differentiation (see `DerivativeSymbolsScope`), and makes
//! each distinct node cost its work once instead of once per path.
use super::*;
use crate::expr::Special;

pub(super) struct ScopeMemo {
    /// `d(expr)/d(symbol)` of the subexpressions.
    pub(super) results: DerivativeMemo,
    /// SymPy's `hash` of the arguments `default_fdiff` names dummies by.
    hashes: crate::python_hash::HashMemo,
    /// Nodes with no NaN below them (see [`Context::subs_new`]).
    nan_free: ExprSet,
    /// Nodes whose every `Derivative` is already canonical.
    canonical: ExprSet,
}

impl Default for ScopeMemo {
    fn default() -> Self {
        ScopeMemo {
            results: DerivativeMemo::default(),
            hashes: crate::python_hash::HashMemo::retaining_fixed(),
            nan_free: ExprSet::default(),
            canonical: ExprSet::default(),
        }
    }
}

fn with_scope<R>(f: impl FnOnce(&mut ScopeMemo) -> R) -> Option<R> {
    DERIVATIVE_MEMO.with(|m| m.borrow_mut().as_mut().map(f))
}

/// `hash(e)` as SymPy computes it with `PYTHONHASHSEED=0`, whatever the seed of
/// this process is, each node hashed once per differentiation.
pub(super) fn structural_hash(e: &Expr) -> Option<u64> {
    use crate::python_hash::{HashMemo, structural_hash_with};
    with_scope(|m| structural_hash_with(e, &mut m.hashes))
        .unwrap_or_else(|| structural_hash_with(e, &mut HashMemo::retaining_fixed()))
}

/// Give the derivatives of functions of `dummy`, which stands for `value` during
/// this differentiation, the dummies that those of `value` have.
pub(super) fn stands_for(dummy: &Expr, value: &Expr) {
    with_scope(|m| m.hashes.stands_for(dummy, value));
}

/// Whether `StrPrinter` might fail on `e`: only through a host class or
/// function, or a held product with a NaN coefficient (`print_mul`).
/// Otherwise printing always succeeds, and a check that prints would cost
/// the size of the written-out tree.
pub(super) fn print_may_fail(e: &Expr) -> bool {
    if e.needs_host() || e.has_opaque() {
        return true;
    }
    let is_nan = |n: &Expr| matches!(n.node(), Node::Special(Special::NaN));
    if e.args().is_empty() {
        return is_nan(e);
    }
    let known = |n: &Expr| with_scope(|m| m.nan_free.contains(n)).unwrap_or(false);
    let mut seen = ExprSet::default();
    let mut stack = vec![e.clone()];
    while let Some(n) = stack.pop() {
        if is_nan(&n) {
            return true;
        }
        if n.args().is_empty() || known(&n) || !seen.insert(n.clone()) {
            continue;
        }
        stack.extend(n.args().iter().cloned());
    }
    with_scope(|m| m.nan_free.extend(seen));
    false
}

impl Context {
    /// Replace every `Derivative` in `e` by its canonical form.
    ///
    /// Subexpressions found canonical before (results of earlier steps of
    /// this differentiation) are not searched again.
    pub(super) fn canonical_derivatives(&self, e: &Expr) -> Result<Expr> {
        let known = |n: &Expr| with_scope(|m| m.canonical.contains(n)).unwrap_or(false);
        // Children before parents, as `post_order`, without entering known
        // subexpressions (nor leaves, which hold no Derivative).
        let mut order = Vec::new();
        let mut seen = ExprSet::default();
        let mut stack = vec![(e.clone(), false)];
        while let Some((n, expanded)) = stack.pop() {
            if expanded {
                if seen.insert(n.clone()) {
                    order.push(n);
                }
                continue;
            }
            if n.args().is_empty() || known(&n) || seen.contains(&n) {
                continue;
            }
            stack.push((n.clone(), true));
            for a in n.args().iter().rev() {
                stack.push((a.clone(), false));
            }
        }
        let mut map: ExprMap<Expr> = ExprMap::default();
        for d in order.iter().filter(|n| is_derivative(n)) {
            let c = self.canonical(d)?;
            if c != *d {
                map.insert(d.clone(), c);
            }
        }
        // A node is canonical when no Derivative at or below it changes.
        let mut dirty = ExprSet::default();
        let mut clean = Vec::new();
        for n in &order {
            if map.contains_key(n) || n.args().iter().any(|a| dirty.contains(a)) {
                dirty.insert(n.clone());
            } else {
                clean.push(n.clone());
            }
        }
        with_scope(|m| m.canonical.extend(clean));
        if map.is_empty() {
            return Ok(e.clone());
        }
        Ok(self.xreplace_one(e, &map))
    }
}
