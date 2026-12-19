//! Composition for owner tests; never an upward kernel dependency.

pub(crate) fn install_subsystems() {
    crate::install();
    bela_sets::install();
    bela_special::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_matrix::install();
    bela_matrices::install();
}
