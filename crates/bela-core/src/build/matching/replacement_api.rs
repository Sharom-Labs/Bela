//! Single-pair structural replacement, independent of sets and solvers.

use crate::expr::{Context, Expr};
use crate::hash::ExprMap;

impl Context {
    pub fn xreplace1(&self, e: &Expr, old: &Expr, new: &Expr) -> Expr {
        let mut map = ExprMap::default();
        map.insert(old.clone(), new.clone());
        self.xreplace_one(e, &map)
    }
}
