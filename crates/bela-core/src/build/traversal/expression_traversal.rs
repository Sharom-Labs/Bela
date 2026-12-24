//! General expression transformations, independent of simplification algorithms.
use crate::expr::{Context, Expr};
use crate::order::sympy_args;

impl Context {
    /// `bottom_up(rv, F)`: `F` applied to each node with arguments, after
    /// its arguments (`atoms=False`).
    pub fn bottom_up(&self, rv: &Expr, f: &mut dyn FnMut(&Expr) -> Expr) -> Expr {
        let args = sympy_args(rv);
        if args.is_empty() {
            return rv.clone();
        }
        let new: Vec<Expr> = args
            .iter()
            .map(|a| crate::recursion::nested_or(|| a.clone(), || self.bottom_up(a, f)))
            .collect();
        let rv = if new != args {
            self.rebuild_or_defer(rv.node(), new)
        } else {
            rv.clone()
        };
        f(&rv)
    }

    /// `e.xreplace(Transform(func, filter))`: nodes passing `filter` are
    /// replaced (and not entered); others are rebuilt from their
    /// arguments.
    pub fn xreplace_transform(
        &self,
        e: &Expr,
        filter: &dyn Fn(&Expr) -> bool,
        func: &dyn Fn(&Expr) -> Expr,
    ) -> Expr {
        if filter(e) {
            return func(e);
        }
        let args = sympy_args(e);
        if args.is_empty() {
            return e.clone();
        }
        let new: Vec<Expr> = args
            .iter()
            .map(|a| {
                crate::recursion::nested_or(
                    || a.clone(),
                    || self.xreplace_transform(a, filter, func),
                )
            })
            .collect();
        if new == args {
            e.clone()
        } else {
            self.rebuild_or_defer(e.node(), new)
        }
    }
}
