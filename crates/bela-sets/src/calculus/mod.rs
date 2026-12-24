//! Domain, range, singularity and periodicity algorithms owned by bela-sets.
//! Move together with sets: these algorithms and set inequalities recurse.
#[allow(unused_imports)]
use crate::prelude::*;

mod monotonic_pieces;
pub mod singularities;
pub mod util;
pub mod zero_power_domain;
