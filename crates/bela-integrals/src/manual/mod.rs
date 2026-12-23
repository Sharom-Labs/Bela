//! `manualintegrate` (`sympy/integrals/manualintegrate.py`): integration
//! the way a student does it by hand, as a tree of [`Rule`]s.
//!
//! - [`rules`]: the `Rule` classes, as [`Rule`] and [`Kind`];
//! - [`construct`]: `Rule::from_fields`, a rule from its class and fields;
//! - [`eval`]: `Rule.eval`, the antiderivative of a rule;
//! - [`steps`]: `integral_steps`, the rule selection, and `manualintegrate`;
//! - [`substitution`]: `manual_diff`, `manual_subs`, `find_substitutions`
//!   and `substitution_rule`;
//! - [`parts`]: integration by parts (`_parts_rule`, `parts_rule`);
//! - [`trig`]: the trigonometric and hyperbolic rules;
//! - [`algebraic`]: powers, quadratics and square roots;
//! - [`special`]: the special functions, orthogonal polynomials,
//!   `Heaviside` and `DiracDelta`.
//!
//! SymPy keeps two module-level caches, which bela keeps per thread: the
//! integrands whose steps are being computed (to break cycles) and how
//! often each `u` of integration by parts has been used.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub(crate) mod algebraic;
pub mod by_name;
pub mod construct;
pub(crate) mod eval;
pub(crate) mod parts;
pub mod rules;
mod shape;
pub(crate) mod special;
pub(crate) mod steps;
pub(crate) mod substitution;
pub(crate) mod trig;
pub(crate) mod util;

#[cfg(test)]
mod tests;

use std::cell::RefCell;

use crate::error::Result;
use crate::expr::Expr;
use crate::hash::ExprMap;

pub use rules::{Field, IKind, Kind, Rule};

/// SymPy's `_integral_cache`, `_parts_u_cache` and `_cache_dummy`.
#[derive(Default)]
struct Caches {
    dummy: Option<Expr>,
    integral: Vec<Expr>,
    parts_u: ExprMap<i64>,
    /// Nested and total calls of `integral_steps` for the outermost integral.
    search_depth: u32,
    search_steps: u32,
}

/// Steps after which the search for one antiderivative gives up. Rules that rewrite,
/// substitute, and integrate by parts feed each other, so some integrands with symbolic
/// exponents would otherwise be searched for hours. The integrals of the test suite that
/// need the most take about 500.
const MAX_STEPS: u32 = 1000;

/// A step of the search in progress. Leaving it also when unwinding keeps the count of
/// one integral out of the next.
pub(crate) struct SearchStep;

impl Drop for SearchStep {
    fn drop(&mut self) {
        CACHES.with_borrow_mut(|c| c.search_depth -= 1);
    }
}

thread_local! {
    static CACHES: RefCell<Caches> = RefCell::new(Caches::default());
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualContextInternal {
    /// `_cache_dummy`, the `Dummy("z")` the cache keys use for the
    /// variable.
    fn manual_cache_dummy(&self) -> Result<Expr>;
    /// `integrand.xreplace({symbol: _cache_dummy})`.
    fn manual_cache_key(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// Whether `key` is in `_integral_cache`; if not, add it.
    fn integral_cache_enter(&self, key: &Expr) -> bool;
    fn integral_cache_leave(&self, key: &Expr);
    /// `_parts_u_cache[key]`.
    fn parts_u_count(&self, key: &Expr) -> i64;
    /// `_parts_u_cache[key] += 1`.
    fn parts_u_bump(&self, key: &Expr);
    /// `_parts_u_cache.clear()`.
    fn parts_u_clear(&self);
    /// Count a step of the search, which lasts as long as the result is held. `None` once
    /// the outermost integral has used up [`MAX_STEPS`].
    fn search_step(&self) -> Option<SearchStep>;
}

impl ManualContextInternal for crate::Context {
    fn manual_cache_dummy(&self) -> Result<Expr> {
        if let Some(d) = CACHES.with_borrow(|c| c.dummy.clone())
            && self.owns(&d)
        {
            return Ok(d);
        }
        let d = self.dummy(Some("z"), &[], None)?;
        CACHES.with_borrow_mut(|c| {
            *c = Caches {
                dummy: Some(d.clone()),
                ..Default::default()
            }
        });
        Ok(d)
    }
    fn manual_cache_key(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let z = self.manual_cache_dummy()?;
        self.mxreplace(e, &[(x.clone(), z)])
    }
    fn integral_cache_enter(&self, key: &Expr) -> bool {
        CACHES.with_borrow_mut(|c| {
            if c.integral.contains(key) {
                true
            } else {
                c.integral.push(key.clone());
                false
            }
        })
    }
    fn integral_cache_leave(&self, key: &Expr) {
        CACHES.with_borrow_mut(|c| c.integral.retain(|k| k != key));
    }
    fn parts_u_count(&self, key: &Expr) -> i64 {
        CACHES.with_borrow(|c| c.parts_u.get(key).copied().unwrap_or(0))
    }
    fn parts_u_bump(&self, key: &Expr) {
        CACHES.with_borrow_mut(|c| *c.parts_u.entry(key.clone()).or_insert(0) += 1);
    }
    fn search_step(&self) -> Option<SearchStep> {
        CACHES.with_borrow_mut(|c| {
            if c.search_depth == 0 {
                c.search_steps = 0;
            }
            c.search_steps += 1;
            if c.search_steps > MAX_STEPS {
                return None;
            }
            c.search_depth += 1;
            Some(SearchStep)
        })
    }
    fn parts_u_clear(&self) {
        CACHES.with_borrow_mut(|c| c.parts_u.clear());
    }
}
