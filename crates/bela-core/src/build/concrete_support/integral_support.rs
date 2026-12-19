//! The single-variable integration shorthand shared by FPS and ODE solvers.
use crate::error::Result;
use crate::expr::{Context, Expr};

impl Context {
    /// `integrate(f, x)` through the kernel's installed integration hook.
    pub fn integrate_x(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        self.integrate_limits(f, &[self.tuple_(vec![x.clone()])])
    }
}
