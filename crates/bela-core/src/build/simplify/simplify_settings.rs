//! Compatibility facade for kernel simplification wire data and delegates.
//! Callback state and scoped guards are owned by `bela-simplify::settings`.

pub use crate::ext::simplify::SimplifyOpts;
use crate::{Context, Expr, Result};

/// Run a kernel simplification with the default measure, restoring on unwind.
pub fn with_default_simplify_measure<T>(f: impl FnOnce() -> T) -> T {
    let _restore = crate::ext::simplify::enter_default_measure();
    f()
}

impl Context {
    /// Count operations, or use the currently installed owner measure.
    pub fn simplify_measure(&self, e: &Expr) -> f64 {
        crate::ext::simplify::measure(self, e)
    }

    /// `simplify(expr, ratio, measure, rational, inverse, doit)`, through
    /// the registered simplification subsystem.
    pub fn simplify(&self, expr: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        crate::ext::simplify::simplify(self, expr, opts)
    }

    /// `trigsimp(expr, inverse, method=method)` for the `matching` and
    /// `fu` methods, through the registered simplification subsystem.
    pub fn trigsimp(&self, e: &Expr, method: &str, inverse: bool) -> Result<Expr> {
        crate::ext::simplify::trigsimp(self, e, method, inverse)
    }
}
