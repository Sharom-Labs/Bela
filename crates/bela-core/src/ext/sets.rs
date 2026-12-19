//! Evaluated set operations called by the kernel.

use std::sync::OnceLock;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func};

fn not_installed(op: &str) -> Error {
    Error::Unsupported(format!("{op}: the sets subsystem is not installed"))
}

/// Expression-only service implemented by the sets subsystem.
pub trait Sets: Send + Sync {
    fn union2(&self, cx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
        let _ = (cx, a, b);
        Err(not_installed("union2"))
    }

    fn finite_set(&self, cx: &Context, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        let _ = (cx, args, evaluate);
        Err(not_installed("finite_set"))
    }

    fn interval(&self, cx: &Context, start: &Expr, end: &Expr, lo: bool, ro: bool) -> Result<Expr> {
        let _ = (cx, start, end, lo, ro);
        Err(not_installed("interval"))
    }

    fn set_inf(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        let _ = (cx, s);
        Err(not_installed("set_inf"))
    }

    fn set_sup(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        let _ = (cx, s);
        Err(not_installed("set_sup"))
    }

    fn set_union(&self, cx: &Context, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        let _ = (cx, args, evaluate);
        Err(not_installed("set_union"))
    }

    fn set_is_subset(&self, cx: &Context, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        let _ = (cx, a, b);
        Err(not_installed("set_is_subset"))
    }

    fn intersect2(&self, cx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
        let _ = (cx, a, b);
        Err(not_installed("intersect2"))
    }

    fn as_set(&self, cx: &Context, b: &Expr) -> Result<Expr> {
        let _ = (cx, b);
        Err(not_installed("as_set"))
    }

    fn set_complement(&self, cx: &Context, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr> {
        let _ = (cx, a, b, evaluate);
        Err(not_installed("set_complement"))
    }

    fn set_contains(&self, cx: &Context, s: &Expr, other: &Expr) -> Result<Expr> {
        let _ = (cx, s, other);
        Err(not_installed("set_contains"))
    }

    fn set_in(&self, cx: &Context, s: &Expr, other: &Expr) -> Result<bool> {
        let _ = (cx, s, other);
        Err(not_installed("set_in"))
    }

    fn set_elements(&self, cx: &Context, s: &Expr) -> Result<Vec<Expr>> {
        let _ = (cx, s);
        Err(not_installed("set_elements"))
    }

    fn set_is_empty(&self, cx: &Context, s: &Expr) -> Result<Option<bool>> {
        let _ = (cx, s);
        Err(not_installed("set_is_empty"))
    }

    fn continuous_domain(
        &self,
        cx: &Context,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr> {
        let _ = (cx, f, symbol, domain);
        Err(not_installed("continuous_domain"))
    }

    fn set_rebuild(&self, cx: &Context, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        let _ = (cx, k, args);
        Err(not_installed("set_rebuild"))
    }

    fn imageset_doit(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        let _ = (cx, s);
        Err(not_installed("imageset_doit"))
    }

    fn set_is_eq(&self, cx: &Context, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>> {
        let _ = (cx, lhs, rhs);
        Err(not_installed("set_is_eq"))
    }

    fn solve_inequality_(&self, cx: &Context, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr> {
        let _ = (cx, ie, s, linear);
        Err(not_installed("solve_inequality_"))
    }

    fn set_boundary(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        let _ = (cx, s);
        Err(not_installed("set_boundary"))
    }

    fn set_first(&self, cx: &Context, s: &Expr) -> Result<Option<Expr>> {
        let _ = (cx, s);
        Err(not_installed("set_first"))
    }

    fn set_interior(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        let _ = (cx, s);
        Err(not_installed("set_interior"))
    }

    fn set_intersection(&self, cx: &Context, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        let _ = (cx, args, evaluate);
        Err(not_installed("set_intersection"))
    }

    fn solve_univariate_inequality_full(
        &self,
        cx: &Context,
        expr: &Expr,
        gv: &Expr,
        relational: bool,
        domain: &Expr,
        continuous: bool,
    ) -> Result<Expr> {
        let _ = (cx, expr, gv, relational, domain, continuous);
        Err(not_installed("solve_univariate_inequality_full"))
    }

    fn range_getitem(&self, cx: &Context, r: &Expr, i: i64) -> Result<Expr> {
        let _ = (cx, r, i);
        Err(not_installed("range_getitem"))
    }

    fn power_set_as_finite_set(&self, cx: &Context, arg: &Expr) -> Result<Option<Expr>> {
        let _ = (cx, arg);
        Err(not_installed("power_set_as_finite_set"))
    }

    fn finite_set_as_power_set(&self, cx: &Context, args: &[Expr]) -> Result<Option<Expr>> {
        let _ = (cx, args);
        Err(not_installed("finite_set_as_power_set"))
    }

    fn setexpr_eval_class(&self, cx: &Context, se: &Expr, f: Func) -> Result<Expr> {
        let _ = (cx, se, f);
        Err(not_installed("setexpr_eval_class"))
    }
}

struct Uninstalled;
impl Sets for Uninstalled {}
static UNINSTALLED: Uninstalled = Uninstalled;
static SETS: OnceLock<&'static dyn Sets> = OnceLock::new();

/// Register the implementation; the first registration wins.
pub fn register(sets: &'static dyn Sets) {
    let _ = SETS.set(sets);
}

pub fn operations() -> &'static dyn Sets {
    SETS.get().copied().unwrap_or_else(|| {
        let _ = super::required::missing("bela-sets", "evaluated set operations");
        &UNINSTALLED
    })
}

#[cfg(test)]
#[path = "sets/tests.rs"]
mod tests;
