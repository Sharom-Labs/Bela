//! Composition for owner tests; never an upward kernel dependency.

pub(crate) fn install_subsystems() {
    bela_logic::install();
    bela_sets::install();
    bela_special::install();
    bela_codegen::install();
    bela_simplify::install();
    bela_polys_factor::install();
    bela_polytools::install();
    crate::install();
    bela_matrix::install();
    bela_matrices::install();
}
