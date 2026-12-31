//! A port of SymPy's polynomial manipulation module (`sympy.polys`).
//!
//! Each function keeps its SymPy name (`dup_*` for univariate, `dmp_*` for
//! multivariate dense polynomials) and its exact behaviour, so results match
//! SymPy coefficient for coefficient.

pub mod agca;
pub mod anp;
pub mod appellseqs;
pub mod densearith;
pub mod densebasic;
pub mod densesmall;
pub mod densetools;
pub mod distributedmodules;
pub mod domain;
pub mod domain_names;
pub mod euclidtools;
pub mod ex;
mod f4;
#[cfg(any(test, feature = "factor-test-support"))]
#[doc(hidden)]
pub mod factor_profile;
pub mod factorization;
pub mod ff;
pub mod fields;
pub mod finext;
pub mod floats;
pub mod galoistools;
pub mod gauss;
pub mod gfdomain;
pub mod gfsolve;
pub mod groebner;
pub mod groebnertools;
#[doc(hidden)]
pub mod integer_backend;
pub mod intgcd;
pub mod matrices;
pub mod modulargcd;
pub mod numberfields;
pub mod orderings;
pub mod orthopolys;
pub use bela_polys_support::polyconfig;
#[cfg(test)]
mod polyconfig_tests;
pub mod primes;
pub mod puiseux;
pub mod pythonrational;
pub mod rings;
pub mod solvers;
pub mod specialpolys;
pub mod sqfreetools;
#[doc(hidden)]
pub mod zmod;
