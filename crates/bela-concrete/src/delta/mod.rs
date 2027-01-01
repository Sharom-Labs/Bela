//! Sums and products containing the Kronecker delta
//! (`sympy/concrete/delta.py`): the helpers that find, extract and
//! simplify a delta that is nonzero for a single value of the index. The
//! sum and the product themselves are in [`sum_product`].
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub mod sum_product;

use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node};
use crate::ext::solve::{SolveFlags, SolveOutput};
use crate::order::sympy_args;
use crate::traverse::post_order;

pub(crate) fn is_delta(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::KroneckerDelta, _))
}

fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

/// Whether `e` has a `KroneckerDelta` in it.
pub(crate) fn has_delta(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(is_delta)
}

/// Compatibility helper for a single Kronecker delta.
pub fn simplify_delta(c: &crate::Context, e: &Expr) -> Result<Expr> {
    c.simplify_delta(e)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DeltaContext {
    /// `_extract_delta(expr, index)`: the simple delta and the rest
    /// (`(None, expr)` without one).
    fn extract_delta(&self, e: &Expr, index: &Expr) -> Result<(Option<Expr>, Expr)>;
}

impl DeltaContext for crate::Context {
    fn extract_delta(&self, e: &Expr, index: &Expr) -> Result<(Option<Expr>, Expr)> {
        if !self.has_simple_delta(e, index)? {
            return Ok((None, e.clone()));
        }
        if is_delta(e) {
            return Ok((Some(e.clone()), self.one()));
        }
        if !matches!(e.node(), Node::Mul(_)) {
            return Err(Error::InvalidArgument("Incorrect expr".into()));
        }
        let mut delta = None;
        let mut terms = Vec::new();
        for a in sympy_args(e) {
            if delta.is_none() && self.is_simple_delta(&a, index)? {
                delta = Some(a);
            } else {
                terms.push(a);
            }
        }
        Ok((delta, self.mul_(terms)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DeltaContextInternal {
    /// `_is_simple_delta(delta, index)`: a `KroneckerDelta` whose
    /// `args[0] - args[1]` is a polynomial of degree 1 in `index`.
    fn is_simple_delta(&self, delta: &Expr, index: &Expr) -> Result<bool>;
    /// `_has_simple_delta(expr, index)`.
    fn has_simple_delta(&self, e: &Expr, index: &Expr) -> Result<bool>;
    /// `_expand_delta(expr, index)`: the first sum with a simple delta in
    /// a product distributed.
    fn expand_delta(&self, e: &Expr, index: &Expr) -> Result<Expr>;
    /// `solve(eqs, dict=True)`: the solution dicts.
    fn delta_solve_dicts(&self, eqs: Vec<Expr>, bare: bool) -> Result<Vec<Vec<(Expr, Expr)>>>;
    /// `_remove_multiple_delta(expr)`: products of deltas evaluated.
    fn remove_multiple_delta(&self, e: &Expr) -> Result<Expr>;
    /// `_simplify_delta(expr)`: a delta's indices in their simplest form.
    fn simplify_delta(&self, e: &Expr) -> Result<Expr>;
}

impl DeltaContextInternal for crate::Context {
    fn is_simple_delta(&self, delta: &Expr, index: &Expr) -> Result<bool> {
        if !is_delta(delta) || !has(delta, index) {
            return Ok(false);
        }
        let a = delta.args();
        let diff = self.sub_(&a[0], &a[1]);
        Ok(
            match self.as_poly_opt(&diff, std::slice::from_ref(index))? {
                Some(p) => !self.poly_is_zero(&p) && self.poly_degree(&p, 0) == Some(1),
                None => false,
            },
        )
    }
    fn has_simple_delta(&self, e: &Expr, index: &Expr) -> Result<bool> {
        if has_delta(e) {
            if self.is_simple_delta(e, index)? {
                return Ok(true);
            }
            if matches!(e.node(), Node::Add(_) | Node::Mul(_)) {
                for a in sympy_args(e) {
                    if self.has_simple_delta(&a, index)? {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
    fn expand_delta(&self, e: &Expr, index: &Expr) -> Result<Expr> {
        if !matches!(e.node(), Node::Mul(_)) {
            return Ok(e.clone());
        }
        let mut found = false;
        let mut terms = vec![self.one()];
        for h in sympy_args(e) {
            if !found && matches!(h.node(), Node::Add(_)) && self.has_simple_delta(&h, index)? {
                found = true;
                terms = sympy_args(&h)
                    .into_iter()
                    .map(|t| self.mul_(vec![terms[0].clone(), t]))
                    .collect();
            } else {
                terms = terms
                    .into_iter()
                    .map(|t| self.mul_(vec![t, h.clone()]))
                    .collect();
            }
        }
        Ok(self.add_(terms))
    }
    fn delta_solve_dicts(&self, eqs: Vec<Expr>, bare: bool) -> Result<Vec<Vec<(Expr, Expr)>>> {
        let flags = SolveFlags {
            dict: true,
            ..SolveFlags::default()
        };
        Ok(
            match crate::ext::solve::solve(self, eqs, bare, vec![], false, flags)? {
                SolveOutput::Dicts(v) => v,
                SolveOutput::Dict(d) => vec![d],
                _ => vec![],
            },
        )
    }
    fn remove_multiple_delta(&self, e: &Expr) -> Result<Expr> {
        if let Node::Add(_) = e.node() {
            let args = sympy_args(e)
                .iter()
                .map(|a| self.remove_multiple_delta(a))
                .collect::<Result<Vec<_>>>()?;
            return Ok(self.add_(args));
        }
        if !matches!(e.node(), Node::Mul(_)) {
            return Ok(e.clone());
        }
        let mut eqs = vec![];
        let mut newargs = vec![];
        for a in sympy_args(e) {
            if is_delta(&a) {
                eqs.push(self.sub_(&a.args()[0], &a.args()[1]));
            } else {
                newargs.push(a);
            }
        }
        if eqs.is_empty() {
            return Ok(e.clone());
        }
        let solns = match self.delta_solve_dicts(eqs, false) {
            Err(Error::NotImplemented(_)) => return Ok(e.clone()),
            solns => solns?,
        };
        match solns.len() {
            0 => Ok(self.zero()),
            1 => {
                for (k, v) in &solns[0] {
                    newargs.push(self.kronecker_delta(k, v, None)?);
                }
                let e2 = self.mul_(newargs);
                if *e != e2 {
                    return self.remove_multiple_delta(&e2);
                }
                Ok(e.clone())
            }
            _ => Ok(e.clone()),
        }
    }
    fn simplify_delta(&self, e: &Expr) -> Result<Expr> {
        // Solving the equality alone does not preserve a supplied range.
        if is_delta(e) && e.args().len() == 2 {
            let eq = self.sub_(&e.args()[0], &e.args()[1]);
            match self.delta_solve_dicts(vec![eq], true) {
                Ok(slns) if slns.len() == 1 => {
                    let ds = slns[0]
                        .iter()
                        .map(|(k, v)| self.kronecker_delta(k, v, None))
                        .collect::<Result<Vec<_>>>()?;
                    return Ok(self.mul_(ds));
                }
                Ok(_) | Err(Error::NotImplemented(_)) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(e.clone())
    }
}
