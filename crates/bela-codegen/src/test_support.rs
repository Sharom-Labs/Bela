//! Composition for codegen owner unit tests.
pub(crate) fn install_subsystems() {
    bela_evalf::install();
    bela_logic::install();
    bela_sets::install();
    bela_special::install();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_matrix::install();
    bela_matrices::install();
}
