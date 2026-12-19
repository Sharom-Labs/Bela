//! Kernel composition and polynomial decomposition service.
use crate::{Context, Expr, Result};
impl Context {
    pub fn decompogen(&self, f: &Expr, symbol: &Expr) -> Result<Vec<Expr>> {
        crate::ext::polys::polys().decompogen(self, f, symbol)
    }

    /// `compogen(g_s, symbol)`: the composition of the functions.
    pub fn compogen(&self, g_s: &[Expr], symbol: &Expr) -> Result<Expr> {
        if g_s.len() == 1 {
            return Ok(g_s[0].clone());
        }
        let composed = self.subs(&g_s[0], symbol, &g_s[1])?;
        if g_s.len() == 2 {
            return Ok(composed);
        }
        let mut rest = vec![composed];
        rest.extend(g_s[2..].iter().cloned());
        self.compogen(&rest, symbol)
    }
}
