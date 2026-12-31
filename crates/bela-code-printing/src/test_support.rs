//! Printers select codegen macros and tensor index algorithms too.
pub(crate) fn install_subsystems() {
    bela_evalf::install();
    bela_logic::install();
    bela_sets::install();
    bela_special::install();
    bela_codegen::install();
    bela_simplify::install();
    bela_tensor::install();
    bela_series::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_stats::install();
    bela_vector::install();
    bela_assumptions::install();
    bela_matrix::install();
    bela_matrices::install();
}
