//! `expr.replace(query, value)` with SymPy's bottom-up walk (`bottom_up`
//! of `sympy/core/traversal.py`), shared by simplification, the solvers,
//! code generation and polynomial factoring.

use crate::Result;
use crate::expr::{Context, Expr};
use crate::order::sympy_args;
use crate::per_node::PerNode;

impl Context {
    /// `expr.replace(query, value)` with SymPy's bottom-up walk (`simultaneous=False`
    /// and `True` agree for these value functions). `f` may note what it
    /// changed, but has to answer the same for the same node: a node that
    /// occurs often is walked once ([`PerNode`]).
    pub fn replace_bottom_up(
        &self,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
    ) -> Result<Expr> {
        self.replace_bottom_up_in(e, f, &mut PerNode::default())
    }

    fn replace_bottom_up_in(
        &self,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr> {
        if let Some(done) = known.get(e) {
            return Ok(done);
        }
        let dummies = crate::expr::dummy_count();
        let rv = crate::recursion::nested(|| self.replace_bottom_up_guarded(e, f, known))??;
        known.keep_pure(e, &rv, dummies);
        Ok(rv)
    }

    fn replace_bottom_up_guarded(
        &self,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr> {
        let args = sympy_args(e);
        let mut rv = e.clone();
        if !args.is_empty() {
            let mut new = Vec::with_capacity(args.len());
            for a in &args {
                new.push(self.replace_bottom_up_in(a, f, known)?);
            }
            if new != args {
                rv = self.rebuild(e.node(), new)?;
            }
        }
        Ok(f(&rv)?.unwrap_or(rv))
    }

    /// [`Self::replace_bottom_up`] for a value function that depends only
    /// on the node it is given: a subexpression that occurs several times
    /// is walked once (SymPy's tree walk visits it at every occurrence,
    /// with the same result each time).
    pub fn replace_bottom_up_pure(
        &self,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
    ) -> Result<Expr> {
        let mut memo = crate::hash::ExprMap::default();
        self.replace_bottom_up_memo(e, f, &mut memo)
    }

    fn replace_bottom_up_memo(
        &self,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Option<Expr>>,
        memo: &mut crate::hash::ExprMap<Expr>,
    ) -> Result<Expr> {
        if !crate::pure::verifying()
            && let Some(r) = memo.get(e)
        {
            crate::pure::hit();
            if e.needs_host() && crate::pure::debug() {
                let fresh = crate::pure::verify(|| self.replace_bottom_up(e, f))?;
                if *r != fresh {
                    return Err(crate::pure::mismatch());
                }
            }
            return Ok(r.clone());
        }
        // A result that numbered Dummies isn't kept: a hit would skip
        // numbering them. Nor is one over a user class's instances, whose
        // hooks may answer differently from call to call.
        let dummies = crate::expr::dummy_count();
        let keep = !e.has_impure_opaque();
        let r = crate::recursion::nested(|| -> Result<Expr> {
            let args = sympy_args(e);
            let mut rv = e.clone();
            if !args.is_empty() {
                let mut new = Vec::with_capacity(args.len());
                for a in &args {
                    new.push(self.replace_bottom_up_memo(a, f, memo)?);
                }
                if new != args {
                    rv = self.rebuild(e.node(), new)?;
                }
            }
            Ok(f(&rv)?.unwrap_or(rv))
        })??;
        if keep && crate::expr::dummy_count() == dummies {
            memo.insert(e.clone(), r.clone());
        }
        Ok(r)
    }
}
