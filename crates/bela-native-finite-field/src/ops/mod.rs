//! Finite-field operations, keeping the old facade registration paths.

#[path = "polys/galois/galois.rs"]
pub mod galois;
#[path = "polys/galois/gf_raw8.rs"]
pub mod gf_raw8;

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));
