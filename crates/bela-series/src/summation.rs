//! Native kernels for power series, summation and extrapolation. A finite
//! prefix by itself is neither a convergence proof nor a tail bound.
pub mod extrapolation;
pub mod laplace;
pub mod pade;
pub mod power;
pub mod regularize;
