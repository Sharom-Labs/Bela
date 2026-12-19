//! Expression-level polynomial operations imported lazily by kernel algorithms.
use crate::{Context, Expr, Result};

impl Context {
    pub fn factor(&self, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        crate::ext::polys::polys().factor(self, e, gens)
    }

    pub fn cancel(&self, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        crate::ext::polys::polys().cancel(self, e, gens)
    }

    pub fn ratsimp(&self, e: &Expr) -> Result<Expr> {
        crate::ext::polys::polys().ratsimp(self, e)
    }

    pub fn together_(&self, e: &Expr) -> Expr {
        crate::ext::polys::polys().together(self, e)
    }
}
