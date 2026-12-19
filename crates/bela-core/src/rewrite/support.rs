//! Shared checked-walk builders; these do not select a rewrite recipe.
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
use crate::{Context, Expr, Func, Integer, Node, Result, Special};

impl Context {
    #[doc(hidden)]
    pub fn rw_pi_half(&self) -> Expr {
        self.div_(&self.special(Special::Pi), &self.int(2))
    }

    #[doc(hidden)]
    pub fn rw_half(&self) -> Expr {
        self.rat(Integer::ONE, Integer::Small(2))
    }

    #[doc(hidden)]
    pub fn rw_func(&self, f: Func, x: &Expr) -> Expr {
        self.func_(f, vec![x.clone()])
    }

    /// `f(x, evaluate=False)`.
    #[doc(hidden)]
    pub fn rw_func_raw(&self, f: Func, x: &Expr) -> Expr {
        self.intern(Node::Func(f, vec![x.clone()].into()))
    }

    #[doc(hidden)]
    pub fn rw_mul(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }

    #[doc(hidden)]
    pub fn rw_add(&self, a: &Expr, b: &Expr) -> Expr {
        self.add_(vec![a.clone(), b.clone()])
    }

    #[doc(hidden)]
    pub fn rw_sq(&self, x: &Expr) -> Expr {
        self.pow_(x, &self.int(2))
    }

    #[doc(hidden)]
    pub fn rw_sqrt(&self, x: &Expr) -> Expr {
        self.pow_(x, &self.rw_half())
    }

    #[doc(hidden)]
    pub fn rw_recip(&self, x: &Expr) -> Expr {
        self.div_(&self.one(), x)
    }

    /// `Piecewise(*pairs)`. bela can't fold a `Piecewise` out of a
    /// condition yet (SymPy's `piecewise_fold`), as `ExprCondPair` says.
    #[doc(hidden)]
    pub fn rw_piecewise(&self, pairs: Vec<(Expr, Expr)>, evaluate: bool) -> Result<Expr> {
        self.piecewise_new(pairs, evaluate)
    }
}

/// `isinstance(e, log)`: the argument of the `log`.
pub fn log_arg(e: &Expr) -> Option<&Expr> {
    match e.node() {
        Node::Func(Func::Log, a) if a.len() == 1 => Some(&a[0]),
        _ => None,
    }
}
