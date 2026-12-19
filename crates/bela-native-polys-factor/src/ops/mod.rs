//! Factorization operations, keeping the old facade registration paths.

use bela_native_polys::ops::polys::domains;

#[path = "polys/dense/mod.rs"]
pub mod dense;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));
