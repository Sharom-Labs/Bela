//! `simplify(expr, **opts)` for kernel code that simplifies (`Expr.equals`,
//! matrix pivoting, the relational and Boolean simplifiers, ...), and
//! `trigsimp` (the vector coordinate systems, `series`), and the few `fu`
//! rules the Fourier series' finite check applies ([`fu_step`]). The
//! simplification subsystem (`bela-simplify`, `crate::simplify` until the
//! peel) registers the implementation; [`crate::Context::simplify`] calls
//! it.

use std::sync::OnceLock;

mod options;
use crate::error::Result;
use crate::expr::{Context, Expr};
pub use options::SimplifyOpts;
pub use options::SimplifyOpts as Options;

/// `simplify(expr, **opts)`.
pub type SimplifyFn = fn(&Context, &Expr, SimplifyOpts) -> Result<Expr>;

static SIMPLIFY: OnceLock<SimplifyFn> = OnceLock::new();

/// Register the simplification subsystem's `simplify` (the first
/// registration wins).
pub fn register(simplify: SimplifyFn) {
    let _ = SIMPLIFY.set(simplify);
}

/// `trigsimp(expr, inverse, method=method)`.
pub type TrigsimpFn = fn(&Context, &Expr, &str, bool) -> Result<Expr>;

static TRIGSIMP: OnceLock<TrigsimpFn> = OnceLock::new();

/// Register the simplification subsystem's `trigsimp` (the first
/// registration wins).
pub fn register_trigsimp(trigsimp: TrigsimpFn) {
    let _ = TRIGSIMP.set(trigsimp);
}

/// `trigsimp(expr, inverse, method=method)` through the registered
/// subsystem.
pub fn trigsimp(c: &Context, expr: &Expr, method: &str, inverse: bool) -> Result<Expr> {
    match TRIGSIMP.get() {
        Some(f) => f(c, expr, method, inverse),
        None => Err(crate::ext::required::missing(
            "bela-simplify",
            "trigsimp: the simplification subsystem is not installed",
        )),
    }
}

/// `simplify(expr, **opts)` through the registered subsystem.
pub fn simplify(c: &Context, expr: &Expr, opts: SimplifyOpts) -> Result<Expr> {
    match SIMPLIFY.get() {
        Some(f) => f(c, expr, opts),
        None => Err(crate::ext::required::missing(
            "bela-simplify",
            "simplify: the simplification subsystem is not installed",
        )),
    }
}

thread_local! {
    static FOR_ENGINE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `f`, where the public `simplify` serves the engine and tries nothing
/// more than [`simplify`] with the default options does.
pub fn for_engine<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            FOR_ENGINE.set(self.0);
        }
    }
    let _restore = Restore(FOR_ENGINE.replace(true));
    f()
}

/// Set whether `simplify` serves the engine on this thread; the value before.
pub(crate) fn replace_for_engine(on: bool) -> bool {
    FOR_ENGINE.replace(on)
}

/// Whether a call of the public `simplify` comes from the user.
pub fn for_user() -> bool {
    !FOR_ENGINE.get()
}

/// The `fu` transformations kernel code applies on its own: SymPy's
/// `series.fourier` imports `TR1`, `TR2`, `TR10` and `sincos_to_sum` from
/// `simplify.fu`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuStep {
    /// `TR1(rv)`: `sec`, `csc` to `1/cos`, `1/sin`.
    Tr1,
    /// `TR2(rv)`: `tan`, `cot` to `sin/cos`, `cos/sin`.
    Tr2,
    /// `TR10(rv)` (`first=True`): expand sines and cosines of sums.
    Tr10,
    /// `sincos_to_sum(expr)`: products and powers of sines and cosines to
    /// sums.
    SincosToSum,
}

/// One [`FuStep`] applied to an expression.
pub type FuStepFn = fn(&Context, FuStep, &Expr) -> Result<Expr>;

static FU_STEP: OnceLock<FuStepFn> = OnceLock::new();

/// Register the simplification subsystem's `fu` steps (the first
/// registration wins).
pub fn register_fu_step(step: FuStepFn) {
    let _ = FU_STEP.set(step);
}

/// Apply one `fu` transformation through the registered subsystem.
pub fn fu_step(c: &Context, step: FuStep, expr: &Expr) -> Result<Expr> {
    match FU_STEP.get() {
        Some(f) => f(c, step, expr),
        None => Err(crate::ext::required::missing(
            "bela-simplify",
            "fu: the simplification subsystem is not installed",
        )),
    }
}

// prep-polysinv: exact simplification stages polynomial tools call. The
// algorithms currently in build may move with simplify independently of
// polytools; neither their option data nor their callers move with them.
pub type PowsimpFn = fn(&Context, &Expr, bool, crate::build::power_options::Combine, bool) -> Expr;
pub type FactorNcFn = fn(&Context, &Expr) -> Result<Expr>;

static POLYNOMIAL_STAGES: OnceLock<(PowsimpFn, FactorNcFn)> = OnceLock::new();

pub fn register_polynomial_stages(powsimp: PowsimpFn, factor_nc: FactorNcFn) {
    let _ = POLYNOMIAL_STAGES.set((powsimp, factor_nc));
}

pub fn powsimp(
    c: &Context,
    e: &Expr,
    deep: bool,
    combine: crate::build::power_options::Combine,
    force: bool,
) -> Result<Expr> {
    match POLYNOMIAL_STAGES.get() {
        Some((power, _)) => Ok(power(c, e, deep, combine, force)),
        None => Err(crate::ext::required::missing(
            "bela-simplify",
            "powsimp: the simplification subsystem is not installed",
        )),
    }
}

pub fn factor_nc(c: &Context, e: &Expr) -> Result<Expr> {
    match POLYNOMIAL_STAGES.get() {
        Some((_, factor)) => factor(c, e),
        None => Err(crate::ext::required::missing(
            "bela-simplify",
            "factor_nc: the simplification subsystem is not installed",
        )),
    }
}

// prep-context: cold host-measure/default-scope boundary. Scalar constructors
// and memo-key snapshots never consult these hooks.
pub struct MeasureScopes {
    pub measure: fn(&Context, &Expr) -> f64,
    pub enter_default: fn() -> Box<dyn std::any::Any>,
}

static MEASURE_SCOPES: OnceLock<MeasureScopes> = OnceLock::new();

pub fn register_measure_scopes(scopes: MeasureScopes) {
    let _ = MEASURE_SCOPES.set(scopes);
}

pub fn measure(c: &Context, e: &Expr) -> f64 {
    match MEASURE_SCOPES.get() {
        Some(scopes) => (scopes.measure)(c, e),
        None => c.count_ops(e) as f64,
    }
}

pub fn enter_default_measure() -> Option<Box<dyn std::any::Any>> {
    MEASURE_SCOPES.get().map(|scopes| (scopes.enter_default)())
}
