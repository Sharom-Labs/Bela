//! `hyperexpand(e, allow_hyper, rewrite, place)` (`sympy/simplify/
//! hyperexpand.py`): the entry point that walks an expression and expands
//! each `hyper` and `meijerg` through `crate::ext::hyperexpand`.
//! `hyper._eval_expand_func` and `meijerg._eval_expand_func` call it too.

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};
use crate::ext::hyperexpand::{self, Rewrite};

impl Context {
    /// Strict hyper expansion for summation and integration callers.
    pub fn hyperexpand_hyper(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<Expr> {
        hyperexpand::hyper(self, ap, bq, z)
    }

    /// Hyper expansion that may leave simpler hypergeometric functions.
    pub fn hyperexpand_hyper_full(
        &self,
        ap: &[Expr],
        bq: &[Expr],
        z: &Expr,
        rewrite: Rewrite,
    ) -> Result<Expr> {
        hyperexpand::hyper_full(self, ap, bq, z, rewrite)
    }

    /// Best-effort expansion of one Meijer G node.
    pub fn meijerg_hyperexpand(
        &self,
        e: &Expr,
        allow_hyper: bool,
        rewrite: Rewrite,
        place: Option<&Expr>,
    ) -> Result<Option<Expr>> {
        hyperexpand::meijer(self, e, allow_hyper, rewrite, place)
    }

    /// One shared traversal for Hyper and G. Unsupported bases remain held;
    /// other failures propagate through the public API, never masquerading as
    /// a successful unchanged result.
    fn hyperexpand_checked(
        &self,
        e: &Expr,
        allow_hyper: bool,
        rewrite: Rewrite,
        place: Option<&Expr>,
    ) -> Result<Expr> {
        // f.replace(hyper, do_replace).replace(meijerg, do_meijer)
        let held = |r: Result<Option<Expr>>| match r {
            Err(Error::Unsupported(_)) => Ok(None),
            result => result,
        };
        let e = self.replace_walk(e, false, &mut |t: &Expr| match t.node() {
            Node::Func(Func::Hyper, a) => {
                let (ap, bq, z) = super::hyper_node::hyper_parts(a);
                held(self.hyperexpand_hyper_full(ap, bq, z, rewrite).map(Some))
            }
            _ => Ok(None),
        })?;
        self.replace_walk(&e, false, &mut |t: &Expr| match t.node() {
            Node::Func(Func::Meijerg, _) => {
                held(self.meijerg_hyperexpand(t, allow_hyper, rewrite, place))
            }
            _ => Ok(None),
        })
    }

    /// Internal best-effort expansion, preserving the existing helper contract.
    pub fn hyperexpand_(&self, e: &Expr) -> Expr {
        self.hyperexpand_checked(e, false, Rewrite::Default, None)
            .unwrap_or_else(|_| e.clone())
    }

    /// `hyperexpand(e)`, for the bindings.
    pub fn hyperexpand(&self, e: &Expr) -> Result<Expr> {
        self.hyperexpand_opts(e, false, Rewrite::Default, None)
    }

    /// `hyperexpand(e, allow_hyper, rewrite, place)`.
    pub fn hyperexpand_opts(
        &self,
        e: &Expr,
        allow_hyper: bool,
        rewrite: Rewrite,
        place: Option<&Expr>,
    ) -> Result<Expr> {
        self.check(e)?;
        self.hyperexpand_checked(e, allow_hyper, rewrite, place)
    }
}
