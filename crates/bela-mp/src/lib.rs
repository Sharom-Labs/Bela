//! Arbitrary-precision binary floating point for bela: a port of
//! mpmath's `libmp` (Copyright (c) Fredrik Johansson and mpmath
//! contributors, BSD-3-Clause), so that bela's `Float` arithmetic and
//! function values are bit-identical to SymPy's, which uses mpmath.
//!
//! The port follows mpmath's pure-Python backend function by function:
//! `int` is `libintmath.py`, `mpf` is `libmpf.py` and `elefun` is
//! `libelefun.py`. Names match mpmath's.

pub mod bigprod;
pub mod context;
pub mod elefun;
pub mod evalf_sum;
pub mod exponent;
pub mod gammazeta;
pub mod identification;
pub mod int;
pub mod mpc;
pub mod mpf;
pub mod polyroots;
pub mod quadrature;
pub mod special;

pub mod wide_mpf;

pub use mpf::{MpError, MpResult, Mpf, Rnd};
