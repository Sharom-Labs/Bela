//! `e.xreplace(dict)` with the dictionary given as pairs.

use crate::expr::{Context, Expr};

impl Context {
    /// `e.xreplace(dict)`.
    pub fn xreplace_pairs_pub(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Expr {
        let map: crate::hash::ExprMap<Expr> = pairs.iter().cloned().collect();
        self.xreplace_one(e, &map)
    }
}
