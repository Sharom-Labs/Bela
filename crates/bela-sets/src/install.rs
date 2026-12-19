//! Registration of evaluated set operations.
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func};
#[allow(unused_imports)]
use crate::prelude::*;

/// Register set operations without constructing expressions or calling another subsystem.
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::ext::sets::register(&SetsHooks);
        crate::primes::install();
        crate::native_numbers::install();
    });
}

struct SetsHooks;

impl crate::ext::sets::Sets for SetsHooks {
    fn union2(&self, cx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
        cx.sets_union2(a, b)
    }

    fn finite_set(&self, cx: &Context, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        cx.sets_finite_set(args, evaluate)
    }

    fn interval(&self, cx: &Context, start: &Expr, end: &Expr, lo: bool, ro: bool) -> Result<Expr> {
        cx.sets_interval(start, end, lo, ro)
    }

    fn set_inf(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        cx.sets_set_inf(s)
    }

    fn set_sup(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        cx.sets_set_sup(s)
    }

    fn set_union(&self, cx: &Context, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        cx.sets_set_union(args, evaluate)
    }

    fn set_is_subset(&self, cx: &Context, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        cx.sets_set_is_subset(a, b)
    }

    fn intersect2(&self, cx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
        cx.sets_intersect2(a, b)
    }

    fn as_set(&self, cx: &Context, b: &Expr) -> Result<Expr> {
        cx.sets_as_set(b)
    }

    fn set_complement(&self, cx: &Context, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr> {
        cx.sets_set_complement(a, b, evaluate)
    }

    fn set_contains(&self, cx: &Context, s: &Expr, other: &Expr) -> Result<Expr> {
        cx.sets_set_contains(s, other)
    }

    fn set_in(&self, cx: &Context, s: &Expr, other: &Expr) -> Result<bool> {
        cx.sets_set_in(s, other)
    }

    fn set_elements(&self, cx: &Context, s: &Expr) -> Result<Vec<Expr>> {
        cx.sets_set_elements(s)
    }

    fn set_is_empty(&self, cx: &Context, s: &Expr) -> Result<Option<bool>> {
        cx.sets_set_is_empty(s)
    }

    fn continuous_domain(
        &self,
        cx: &Context,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr> {
        cx.sets_continuous_domain(f, symbol, domain)
    }

    fn set_rebuild(&self, cx: &Context, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        cx.sets_set_rebuild(k, args)
    }

    fn imageset_doit(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        cx.sets_imageset_doit(s)
    }

    fn set_is_eq(&self, cx: &Context, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>> {
        cx.sets_set_is_eq(lhs, rhs)
    }

    fn solve_inequality_(&self, cx: &Context, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr> {
        cx.sets_solve_inequality_(ie, s, linear)
    }

    fn set_boundary(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        cx.sets_set_boundary(s)
    }

    fn set_first(&self, cx: &Context, s: &Expr) -> Result<Option<Expr>> {
        cx.sets_set_first(s)
    }

    fn set_interior(&self, cx: &Context, s: &Expr) -> Result<Expr> {
        cx.sets_set_interior(s)
    }

    fn set_intersection(&self, cx: &Context, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        cx.sets_set_intersection(args, evaluate)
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
        cx.sets_solve_univariate_inequality_full(expr, gv, relational, domain, continuous)
    }

    fn range_getitem(&self, cx: &Context, r: &Expr, i: i64) -> Result<Expr> {
        cx.sets_range_getitem(r, i)
    }

    fn power_set_as_finite_set(&self, cx: &Context, arg: &Expr) -> Result<Option<Expr>> {
        cx.sets_power_set_as_finite_set(arg)
    }

    fn finite_set_as_power_set(&self, cx: &Context, args: &[Expr]) -> Result<Option<Expr>> {
        cx.sets_finite_set_as_power_set(args)
    }

    fn setexpr_eval_class(&self, cx: &Context, se: &Expr, f: Func) -> Result<Expr> {
        cx.sets_setexpr_eval_class(se, f)
    }
}
