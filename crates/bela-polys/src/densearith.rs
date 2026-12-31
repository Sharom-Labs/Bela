//! Arithmetic of dense recursive polynomials in `K[x]` or `K[X]`, from
//! `sympy/polys/densearith.py`.

#![allow(clippy::only_used_in_recursion)]

#[cfg(test)]
mod norm_tests;
#[cfg(test)]
mod prem_tests;
#[cfg(test)]
mod work_tests;
mod zzmul;

pub(crate) use zzmul::charge_short;

use crate::densebasic::{
    Dmp, dmp_degree, dmp_lc, dmp_one, dmp_one_p, dmp_strip, dmp_zero, dmp_zero_p, dmp_zeros,
    dup_degree, dup_lc, dup_strip,
};
use crate::domain::{Coef, Dom, PResult, PolyError};

mod terms;
pub use terms::*;
mod arithmetic;
pub use arithmetic::*;
mod division;
pub use division::*;
#[cfg(test)]
use division::{division_failed, prem_cancels_leading};
mod norms;
pub use norms::*;
