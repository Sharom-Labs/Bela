//! Power series as sparse polynomials truncated in one variable, from
//! `sympy/polys/ring_series.py`: truncated products and powers, inverses
//! and roots, and the elementary functions of a series (with the values
//! of the functions at a constant term found as expressions), of
//! `PolyElement`s and `PuiseuxPoly`s alike ([`series::Series`]).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod basic;
pub mod constants;
pub mod elementary;
pub mod inverse;
pub mod polynomial;
pub mod polynomial_print;
pub mod rs_series;
pub mod series;
pub mod trig;
