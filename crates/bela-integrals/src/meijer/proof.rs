//! When `meijerint_indefinite(f, x)` is `None` in SymPy too.
//!
//! The native Meijer rewrite covers only part of SymPy's lookup table and
//! of its recursive Mellin-transform method, so a native `None` alone
//! doesn't say that SymPy's method fails. Integration dispatch may move on
//! to the next method only when SymPy's would fail for a structural
//! reason this module can check:
//!
//! - `meijerint_indefinite` tries `_meijerint_indefinite_1` on `f` shifted
//!   by each splitting point (and 0), then on `f` with its hyperbolic
//!   functions rewritten as exponentials. Each fails exactly when
//!   `_rewrite1` does: when `_rewrite_single` fails on the factor `g` of
//!   `f` that `_split_mul` leaves.
//! - `_rewrite_single(g)` fails when no lookup-table formula matches `g`
//!   and the recursive Mellin transform fails. A formula can only match
//!   when `_mytype(g)` is a key of the table; for the keys whose formulas
//!   are a single function of `p*x**q`, the shape of `g` decides it.
//! - The recursive Mellin transform is the ported one
//!   (`meijer::mellin`): its `None` is SymPy's.
//!
//! Every check errs on the side of "SymPy might succeed".
//!
//! Ported from SymPy 1.14 (`sympy/integrals/meijerint.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::has;
use crate::Result;
use crate::expr::{Expr, Func, Node};

/// SymPy's `HyperbolicFunction` classes.
fn hyperbolic(f: Func) -> bool {
    matches!(
        f,
        Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch
    )
}

/// `_mytype(f, x)`: the classes of the outermost functions of `x` in `f`,
/// `None` for one SymPy might classify differently (an instance of a
/// user-defined class).
fn mytype(f: &Expr, x: &Expr, out: &mut Vec<Func>, other: &mut bool) -> bool {
    if !has(f, x) {
        return true;
    }
    match f.node() {
        Node::Func(fun, _) => out.push(*fun),
        Node::Apply(..) => *other = true,
        Node::Opaque(..) => return false,
        _ => {
            for a in f.args() {
                if !mytype(a, x, out, other) {
                    return false;
                }
            }
        }
    }
    true
}

/// `_mytype(g, x)` when every function in it is a built-in one.
pub(super) fn table_key(g: &Expr, x: &Expr, out: &mut Vec<Func>) -> bool {
    let mut other = false;
    mytype(g, x, out, &mut other) && !other
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerProofContextInternal {
    /// `_split_mul(f, x)[2]`: the factor of `f` that is neither constant
    /// nor a power of `x`.
    fn proof_split_rest(&self, f: &Expr, x: &Expr) -> Expr;
    /// Whether no lookup-table formula of SymPy's matches `g`
    /// (`_rewrite_single(g, x, recursive=False)` is None).
    fn proof_no_formula(&self, g: &Expr, x: &Expr) -> Result<bool>;
    /// Whether `_rewrite_single(g, x)` (recursive) is None in SymPy: no
    /// table formula, and the (ported) recursive Mellin transform fails.
    fn proof_rewrite_single_none(&self, g: &Expr, x: &Expr) -> Result<bool>;
    /// Whether SymPy's `meijerint_indefinite(f, x)` is None.
    fn meijerint_indefinite_fails(&self, f: &Expr, x: &Expr) -> Result<bool>;
}

impl MeijerProofContextInternal for crate::Context {
    fn proof_split_rest(&self, f: &Expr, x: &Expr) -> Expr {
        let f = self.expand_power_base_(f);
        let mut g = vec![];
        for a in self.make_mul_args(&f) {
            if a == *x || !has(&a, x) {
                continue;
            }
            if let Node::Pow([base, e]) = a.node()
                && !has(e, x)
            {
                let is_cx = |b: &Expr| {
                    let (_, t) = self.as_independent(b, std::slice::from_ref(x), Some(false));
                    t == *x
                };
                if is_cx(base) || is_cx(&self.expand_mul_(base)) {
                    continue;
                }
            }
            g.push(a);
        }
        self.mul_(g)
    }
    fn proof_no_formula(&self, g: &Expr, x: &Expr) -> Result<bool> {
        if matches!(g.node(), Node::Func(Func::Meijerg, _)) {
            return Ok(false);
        }
        let mut key = vec![];
        let mut other = false;
        if !mytype(g, x, &mut key, &mut other) {
            return Ok(false);
        }
        if other {
            // No key of the table has an undefined function.
            return Ok(true);
        }
        key.sort_by_key(|f| f.name());
        // A key the table doesn't have has no formula.
        Ok(!self.sympy_table_matches(g, x, &key)?.unwrap_or(false))
    }
    fn proof_rewrite_single_none(&self, g: &Expr, x: &Expr) -> Result<bool> {
        if !self.proof_no_formula(g, x)? {
            return Ok(false);
        }
        Ok(self.meijer_rewrite_single_mode(g, x, true)?.is_none())
    }
    fn meijerint_indefinite_fails(&self, f: &Expr, x: &Expr) -> Result<bool> {
        let mut points = super::rewrite::splitting_points(self, f, x)?;
        if !points.iter().any(|p| p.is_zero()) {
            points.push(self.zero());
        }
        points.sort_by_cached_key(crate::order::sort_key);
        for a in points {
            let g = if a.is_zero() {
                f.clone()
            } else {
                self.subs(f, x, &self.add_(vec![x.clone(), a]))?
            };
            let rest = self.proof_split_rest(&g, x);
            if !self.proof_rewrite_single_none(&rest, x)? {
                return Ok(false);
            }
        }
        let has_hyperbolic = crate::traverse::post_order(std::slice::from_ref(f))
            .iter()
            .any(|n| matches!(n.node(), Node::Func(h, _) if hyperbolic(*h)));
        if has_hyperbolic {
            let e = self.replace_bottom_up(f, &mut |n| {
                Ok(match n.node() {
                    Node::Func(h, _) if hyperbolic(*h) => {
                        Some(self.rewrite(n, crate::rewrite::Target::Exp)?)
                    }
                    _ => None,
                })
            })?;
            if e == *f {
                return Ok(false);
            }
            return self.meijerint_indefinite_fails(&e, x);
        }
        Ok(true)
    }
}
