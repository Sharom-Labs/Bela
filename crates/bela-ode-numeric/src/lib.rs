//! Numeric solutions of explicit ordinary differential equation systems.
//!
//! [`reduce`] turns symbolic equations in unknown functions of one variable
//! into a first-order system whose right-hand side is compiled by
//! `bela-eval`, so the integration loop never calls back into a host.
//! [`solve`] integrates it with an adaptive Dormand–Prince 5(4) method and
//! dense output, switching to the L-stable Rosenbrock 2(3) method of
//! Shampine and Reichelt when the problem is detected to be stiff. It
//! integrates twice, at the requested tolerance and ten times tighter, and
//! returns the tighter solution with the largest observed difference
//! between the two as its global error estimate. When the returned pass took
//! long steps and the right-hand side sampled densely along it doesn't
//! account for its change, a third pass with steps capped relative to the
//! interval, and shorter where the samples disagree most, checks that both
//! did not step over the same narrow feature; if it disagrees, the pair is
//! redone from it.
mod dense;
mod dopri;
mod integrate;
mod linalg;
mod peaks;
mod reduce;
mod rosenbrock;
mod solution;
mod system;

pub use reduce::{Condition, Reduced, reduce};
pub use solution::{Solution, solve};
pub use system::Rhs;

/// Which integrator runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    /// Dormand–Prince, switching to Rosenbrock when stiffness is detected.
    #[default]
    Auto,
    /// Dormand–Prince throughout; detected stiffness is only recorded.
    Explicit,
    /// Rosenbrock from the start.
    Implicit,
}

/// Integration settings.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Relative and absolute local error tolerance.
    pub tolerance: f64,
    /// Accepted plus rejected steps allowed in one pass.
    pub max_steps: usize,
    pub method: Method,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            tolerance: 1e-8,
            max_steps: 200_000,
            method: Method::Auto,
        }
    }
}
