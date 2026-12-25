//! Integration-test composition, matching the owner's unit-test fixture.
pub fn install_subsystems() {
    bela_logic::install();
    bela_evalf::install();
    bela_sets::install();
    bela_special::install();
    bela_codegen::install();
    bela_simplify::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_matrix::install();
    bela_matrices::install();
}
