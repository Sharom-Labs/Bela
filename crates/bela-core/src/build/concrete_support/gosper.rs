//! Kernel entry points for the polynomial tools' hypergeometric ratios.
use crate::{Context, Expr, Result};

impl Context {
    pub fn hypersimp(&self, f: &Expr, k: &Expr) -> Result<Option<Expr>> {
        crate::ext::polys::polys().hypersimp(self, f, k)
    }

    pub fn hypersimilar(&self, f: &Expr, g: &Expr, k: &Expr) -> Result<bool> {
        crate::ext::polys::polys().hypersimilar(self, f, g, k)
    }
}
