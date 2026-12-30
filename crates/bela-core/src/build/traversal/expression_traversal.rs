//! General expression transformations, independent of simplification algorithms.
use crate::expr::{Context, Expr, dummy_count};
use crate::order::sympy_args;
use crate::per_node::PerNode;

impl Context {
    /// `bottom_up(rv, F)`: `F` applied to each node with arguments, after
    /// its arguments (`atoms=False`).
    pub fn bottom_up(&self, rv: &Expr, f: &mut dyn FnMut(&Expr) -> Expr) -> Expr {
        self.bottom_up_in(rv, f, &mut PerNode::default())
    }

    fn bottom_up_in(
        &self,
        rv: &Expr,
        f: &mut dyn FnMut(&Expr) -> Expr,
        known: &mut PerNode<Expr>,
    ) -> Expr {
        let args = sympy_args(rv);
        if args.is_empty() {
            return rv.clone();
        }
        if let Some(done) = known.get(rv) {
            return done;
        }
        let dummies = dummy_count();
        let new: Vec<Expr> = args
            .iter()
            .map(|a| crate::recursion::nested_or(|| a.clone(), || self.bottom_up_in(a, f, known)))
            .collect();
        let result = if new != args {
            f(&self.rebuild_or_defer(rv.node(), new))
        } else {
            f(rv)
        };
        known.keep_pure(rv, &result, dummies);
        result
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
        self.xreplace_transform_in(e, filter, func, &mut PerNode::default())
    }

    fn xreplace_transform_in(
        &self,
        e: &Expr,
        filter: &dyn Fn(&Expr) -> bool,
        func: &dyn Fn(&Expr) -> Expr,
        known: &mut PerNode<Expr>,
    ) -> Expr {
        if let Some(done) = known.get(e) {
            return done;
        }
        let dummies = dummy_count();
        let result = if filter(e) {
            func(e)
        } else {
            let args = sympy_args(e);
            if args.is_empty() {
                return e.clone();
            }
            let new: Vec<Expr> = args
                .iter()
                .map(|a| {
                    crate::recursion::nested_or(
                        || a.clone(),
                        || self.xreplace_transform_in(a, filter, func, known),
                    )
                })
                .collect();
            if new == args {
                e.clone()
            } else {
                self.rebuild_or_defer(e.node(), new)
            }
        };
        known.keep_pure(e, &result, dummies);
        result
    }
}
