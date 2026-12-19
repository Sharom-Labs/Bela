//! The engine of `sympy.plotting` that needs no plotting backend:
//! `intervalmath`, the interval arithmetic with three-valued validity used
//! to plot implicit regions. The Python bindings wrap these types.
pub mod intervalmath;

/// Plotting printed-form translation (not a printer).
pub mod lambdifier;

/// Honest plot data for the native `plot` operation.
pub mod sample;
