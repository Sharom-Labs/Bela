//! Kernel delegates for evaluated sets; structural readers live in set_node.

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func};
use crate::set_node::is_setexpr;

impl Context {
    pub fn union2(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().union2(self, a, b)
    }

    pub fn finite_set(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        crate::ext::sets::operations().finite_set(self, args, evaluate)
    }

    pub fn interval(&self, start: &Expr, end: &Expr, lo: bool, ro: bool) -> Result<Expr> {
        crate::ext::sets::operations().interval(self, start, end, lo, ro)
    }

    pub fn set_inf(&self, s: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().set_inf(self, s)
    }

    pub fn set_sup(&self, s: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().set_sup(self, s)
    }

    pub fn set_union(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        crate::ext::sets::operations().set_union(self, args, evaluate)
    }

    pub fn set_is_subset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        crate::ext::sets::operations().set_is_subset(self, a, b)
    }

    pub fn intersect2(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().intersect2(self, a, b)
    }

    pub fn as_set(&self, b: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().as_set(self, b)
    }

    pub fn set_complement(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr> {
        crate::ext::sets::operations().set_complement(self, a, b, evaluate)
    }

    pub fn set_contains(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().set_contains(self, s, other)
    }

    pub fn set_in(&self, s: &Expr, other: &Expr) -> Result<bool> {
        crate::ext::sets::operations().set_in(self, s, other)
    }

    pub fn set_elements(&self, s: &Expr) -> Result<Vec<Expr>> {
        crate::ext::sets::operations().set_elements(self, s)
    }

    pub fn set_is_empty(&self, s: &Expr) -> Result<Option<bool>> {
        crate::ext::sets::operations().set_is_empty(self, s)
    }

    pub fn continuous_domain(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().continuous_domain(self, f, symbol, domain)
    }

    pub fn set_rebuild(&self, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        if k.is_singleton_set() {
            return Ok(self.set_singleton(k));
        }
        crate::ext::sets::operations().set_rebuild(self, k, args)
    }

    pub fn imageset_doit(&self, s: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().imageset_doit(self, s)
    }

    pub fn set_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>> {
        crate::ext::sets::operations().set_is_eq(self, lhs, rhs)
    }

    pub fn solve_inequality_(&self, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr> {
        crate::ext::sets::operations().solve_inequality_(self, ie, s, linear)
    }

    pub fn set_boundary(&self, s: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().set_boundary(self, s)
    }

    pub fn set_first(&self, s: &Expr) -> Result<Option<Expr>> {
        crate::ext::sets::operations().set_first(self, s)
    }

    pub fn set_interior(&self, s: &Expr) -> Result<Expr> {
        crate::ext::sets::operations().set_interior(self, s)
    }

    pub fn set_intersection(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        crate::ext::sets::operations().set_intersection(self, args, evaluate)
    }

    pub fn solve_univariate_inequality_full(
        &self,
        expr: &Expr,
        gv: &Expr,
        relational: bool,
        domain: &Expr,
        continuous: bool,
    ) -> Result<Expr> {
        crate::ext::sets::operations()
            .solve_univariate_inequality_full(self, expr, gv, relational, domain, continuous)
    }

    pub fn range_getitem(&self, r: &Expr, i: i64) -> Result<Expr> {
        crate::ext::sets::operations().range_getitem(self, r, i)
    }

    pub fn power_set_as_finite_set(&self, arg: &Expr) -> Result<Option<Expr>> {
        crate::ext::sets::operations().power_set_as_finite_set(self, arg)
    }

    pub fn finite_set_as_power_set(&self, args: &[Expr]) -> Result<Option<Expr>> {
        crate::ext::sets::operations().finite_set_as_power_set(self, args)
    }

    pub fn setexpr_eval_class(&self, se: &Expr, f: Func) -> Result<Expr> {
        crate::ext::sets::operations().setexpr_eval_class(self, se, f)
    }

    /// `f(arg).eval` for a `SetExpr` `arg`: `arg._eval_func(f)`; `None` for
    /// the functions without that rule.
    pub(crate) fn setexpr_eval_func(&self, f: Func, args: &[Expr]) -> Option<Result<Expr>> {
        if args.len() != 1
            || !is_setexpr(&args[0])
            || !matches!(f, Func::Exp | Func::Log | Func::Sin | Func::Cos)
        {
            return None;
        }
        Some(self.setexpr_eval_class(&args[0], f))
    }
}
