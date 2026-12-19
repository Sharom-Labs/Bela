//! `Derivative._eval_subs`: substitution into a derivative, which keeps
//! its variables of differentiation valid (wrapping the derivative in a
//! `Subs` where they would not be).

// Branches are kept in the same shape as the SymPy code they port.
#![allow(clippy::collapsible_if)]

use super::derivative::{VarCount, is_derivative, is_symbol};
use super::subs::Symbols;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::traverse::post_order;

type DummyCache = super::memo::Lru<(super::memo::Setting, Expr, Expr, Expr), Expr>;

thread_local! {
    // Remember only the allocated symbol, never a user hook's answer. This
    // is safe even when a substitution includes impure opaque expressions.
    static INVALID_VARIABLE_DUMMIES: std::cell::RefCell<DummyCache> =
        std::cell::RefCell::default();
}

pub(super) fn clear_memo() {
    let old = INVALID_VARIABLE_DUMMIES.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(old);
}

impl Context {
    /// `Derivative._eval_subs`.
    /// SymPy's `Counter(dict(reversed(self_vc))) - Counter(dict(reversed(old_vc)))`
    /// when every count of `old_vc` is at most that of `self_vc` (`_subset`):
    /// the variables left to differentiate by, or `None` when `old_vc` is not
    /// a subset (or a symbolic count leaves it undecided).
    pub(super) fn derivative_count_difference(
        &self,
        self_vc: &[VarCount],
        old_vc: &[VarCount],
    ) -> Option<Vec<VarCount>> {
        // dict(reversed(vc)): the first count of each variable, in the
        // order of the last occurrences reversed
        let counter = |vc: &[VarCount]| -> Vec<VarCount> {
            let mut out: Vec<VarCount> = Vec::new();
            for (v, c) in vc.iter().rev() {
                match out.iter_mut().find(|(w, _)| w == v) {
                    Some(slot) => slot.1 = c.clone(),
                    None => out.push((v.clone(), c.clone())),
                }
            }
            out
        };
        let (mine, old) = (counter(self_vc), counter(old_vc));
        let count = |m: &[VarCount], v: &Expr| {
            m.iter()
                .find(|(w, _)| w == v)
                .map_or_else(|| self.zero(), |(_, c)| c.clone())
        };
        for (v, c) in &old {
            if self.is_le(c, &count(&mine, v)) != Some(true) {
                return None;
            }
        }
        let mut rest = Vec::new();
        for (v, c) in &mine {
            let n = self.sub_(c, &count(&old, v));
            match self.is_gt(&n, &self.zero()) {
                Some(true) => rest.push((v.clone(), n)),
                Some(false) => {}
                None => return None,
            }
        }
        Some(rest)
    }

    /// `Derivative._eval_subs`, or None for `Basic._subs`'s fallback.
    pub(crate) fn derivative_eval_subs(
        &self,
        d: &Expr,
        old: &Expr,
        new: &Expr,
        symbols: Symbols,
    ) -> Result<Option<Expr>> {
        let vc = Self::variable_count(d);
        let expr = &d.args()[0];
        if vc.iter().any(|(v, _)| v == old) {
            // first handle the counts
            let mut counted = Vec::with_capacity(vc.len());
            for (v, c) in &vc {
                counted.push((v.clone(), self.subs_meaning(c, old, new, symbols)?));
            }
            let e = self.derivative_(expr, counted, false)?;
            if e != *d {
                return if is_derivative(&e) {
                    self.derivative_eval_subs(&e, old, new, symbols)
                } else {
                    self.eval_subs_once(&e, old, new)
                };
            }
        }
        self.derivative_eval_subs_rest(d, vc, old, new, symbols)
            .map(Some)
    }

    fn derivative_eval_subs_rest(
        &self,
        d: &Expr,
        vc: Vec<VarCount>,
        old: &Expr,
        new: &Expr,
        symbols: Symbols,
    ) -> Result<Expr> {
        let expr = &d.args()[0];
        if vc.iter().any(|(v, _)| v == old) && !self.diff_wrt(new)? {
            // new is not a valid variable of differentiation.
            if is_symbol(old) {
                return self.subs_new(d, vec![old.clone()], vec![new.clone()]);
            }
            // SymPy's cached _subs reuses this exact representative until
            // clear_cache(), but different substitutions create Dummies in
            // chronological order. Hash-derived indices made printing order
            // depend on unrelated enum/hash changes (Schwarzschild's Ricci
            // tensor is one example).
            let key = (
                super::memo::Setting::of(self),
                d.clone(),
                old.clone(),
                new.clone(),
            );
            let hit = INVALID_VARIABLE_DUMMIES.with(|m| m.borrow_mut().get(&key));
            let xi = match hit {
                Some(xi) => xi,
                None => {
                    let xi = self.dummy(Some("xi"), &[], None)?;
                    let retired = INVALID_VARIABLE_DUMMIES.with(|m| {
                        let mut m = m.borrow_mut();
                        m.insert_if_absent(key, xi.clone());
                        m.take_retired()
                    });
                    drop(retired);
                    xi
                }
            };
            let map: ExprMap<Expr> = [(old.clone(), xi.clone())].into_iter().collect();
            return self.subs_new(&self.xreplace_one(d, &map), vec![xi], vec![new.clone()]);
        }
        if is_derivative(old) && old.args()[0] == *expr {
            if self.canonical(d)? == self.canonical(old)? {
                return Ok(new.clone());
            }
            // old is a subderivative of self: differentiate new by the rest
            if let Some(rest) = self.derivative_count_difference(&vc, &Self::variable_count(old)) {
                let r = self.derivative_(new, rest, false)?;
                return if is_derivative(&r) {
                    self.canonical(&r)
                } else {
                    Ok(r)
                };
            }
        }
        // `old` a subderivative of `d`: the remaining derivative of `new`.
        if is_derivative(old) && old.args()[0] == *expr {
            // Counter(dict(reversed(variable_count)))
            let counter = |vc: &[VarCount]| {
                let mut m: Vec<(Expr, Expr)> = vec![];
                for (v, c) in vc.iter().rev() {
                    match m.iter_mut().find(|(k, _)| k == v) {
                        Some(slot) => slot.1 = c.clone(),
                        None => m.push((v.clone(), c.clone())),
                    }
                }
                m
            };
            let (old_vars, self_vars) = (counter(&Self::variable_count(old)), counter(&vc));
            let get = |m: &[(Expr, Expr)], k: &Expr| {
                m.iter()
                    .find(|(a, _)| a == k)
                    .map_or_else(|| self.zero(), |(_, c)| c.clone())
            };
            let mut subset = true;
            for (k, c) in &old_vars {
                let le = self.relational(Compound::LessThan, c, &get(&self_vars, k))?;
                if !matches!(le.node(), Node::Special(Special::True)) {
                    subset = false;
                    break;
                }
            }
            if subset {
                let mut rest = vec![];
                for (k, c) in &self_vars {
                    let left = self.sub_(c, &get(&old_vars, k));
                    if matches!(left.as_number(), Some(n) if n.is_positive()) {
                        rest.push((k.clone(), left));
                    }
                }
                let r = self.derivative_(new, rest, false)?;
                return if is_derivative(&r) {
                    self.canonical(&r)
                } else {
                    Ok(r)
                };
            }
        }
        let new_expr = self.subs_meaning(expr, old, new, symbols)?;
        let mut new_vc = Vec::with_capacity(vc.len());
        for (v, c) in &vc {
            new_vc.push((
                self.subs_meaning(v, old, new, symbols)?,
                self.subs_meaning(c, old, new, symbols)?,
            ));
        }
        if expr == old {
            // complete replacement of self.expr
            return self.derivative_(&new_expr, new_vc, false);
        }
        match self.derivative_subs_args(d, new_expr, new_vc, Some(old), Some(new), &|e| {
            self.subs_meaning(e, old, new, symbols)
        })? {
            Some(r) => Ok(r),
            None => self.subs_new(d, vec![old.clone()], vec![new.clone()]),
        }
    }

    /// The rest of `Derivative._eval_subs` once the arguments are
    /// substituted (`newargs`: `new_expr` and `new_vc`), for a substitution
    /// `sub` of `old` by `new` (None for a function class, whose
    /// `free_symbols` are empty). None stands for `Subs(self, old, new)`.
    pub fn derivative_subs_args(
        &self,
        d: &Expr,
        new_expr: Expr,
        mut new_vc: Vec<VarCount>,
        old: Option<&Expr>,
        new: Option<&Expr>,
        sub: &dyn Fn(&Expr) -> Result<Expr>,
    ) -> Result<Option<Expr>> {
        let vc = Self::variable_count(d);
        let expr = &d.args()[0];
        if new_expr != *expr {
            // case (1) can't change expr by introducing something that is
            // in the _wrt_variables if it was already in the expr
            let mut syms = ExprMap::default();
            for (v, _) in &vc {
                if !is_symbol(v) && !syms.contains_key(v) {
                    syms.insert(v.clone(), self.dummy(None, &[], None)?);
                }
            }
            let wrt: ExprSet = vc
                .iter()
                .map(|(v, _)| syms.get(v).unwrap_or(v).clone())
                .collect();
            let free = |e: Option<&Expr>| match e {
                Some(e) => self.free_symbols(&self.xreplace_one(e, &syms)),
                None => ExprSet::default(),
            };
            let forbidden: ExprSet = free(Some(expr)).intersection(&wrt).cloned().collect();
            let (nfree, ofree) = (free(new), free(old));
            if nfree
                .iter()
                .any(|s| !ofree.contains(s) && forbidden.contains(s))
            {
                return Ok(None);
            }
        }
        if new_vc.iter().zip(&vc).any(|((a, _), (b, _))| a != b) {
            // case (2) can't change vars by introducing a variable that is
            // contained in expr
            let atoms = atomic(self, expr);
            for ((nv, _), (ov, _)) in new_vc.iter().zip(&vc) {
                if nv != ov && atoms.contains(nv) {
                    return Ok(None);
                }
            }
            // case (3) an invalid differentiation expression is replaced
            // by a dummy, and the derivative wrapped in a Subs
            let oldv: Vec<Expr> = vc.iter().map(|(v, _)| v.clone()).collect();
            let mut newe = expr.clone();
            let (mut xis, mut pts) = (vec![], vec![]);
            for (i, (vi, _)) in new_vc.iter_mut().enumerate() {
                if !self.diff_wrt(vi)? {
                    let xi = self.dummy(Some(&format!("xi_{i}")), &[], None)?;
                    let map: ExprMap<Expr> = [(oldv[i].clone(), xi.clone())].into_iter().collect();
                    newe = self.xreplace_one(&newe, &map);
                    pts.push(std::mem::replace(vi, xi.clone()));
                    xis.push(xi);
                }
            }
            if !xis.is_empty() {
                // handle any residual substitution in the expression
                let newe = sub(&newe)?;
                let inner = self.derivative_(&newe, new_vc, false)?;
                return self.subs_new(&inner, xis, pts).map(Some);
            }
        }
        // everything was ok
        self.derivative_(&new_expr, new_vc, false).map(Some)
    }
}

/// SymPy's `_atomic(e, recursive=True)`: the free symbols of `e` and its
/// derivatives and function applications.
fn atomic(ctx: &Context, e: &Expr) -> ExprSet {
    let free = ctx.free_symbols(e);
    post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(|p| match p.node() {
            Node::Symbol(_) => free.contains(p),
            Node::Func(..) | Node::Apply(..) => true,
            _ => is_derivative(p),
        })
        .collect()
}
