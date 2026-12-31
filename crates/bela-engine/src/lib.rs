//! The bela engine: the kernel (`bela-core`) together with every
//! subsystem crate, installed.
//!
//! The kernel reaches its subsystems (summation, the assumptions, the
//! solvers, simplification, special functions, stats, vector, the parser,
//! integration, the extension families of physics, tensor and geometry, and
//! the by-name API) only through registered hooks
//! (`docs/design/core-architecture.md`, section 3). [`install_all`]
//! registers all of them, as the Python module's init and both C context
//! constructors do; Rust code that uses the engine without a binding
//! (tests) calls it before building objects.
//!
//! Printing needs no install (`bela_printing::ext` registers rules
//! itself); logic installs its algorithms, and the leaves need no installation.

use std::sync::Once;

/// Install every subsystem with the kernel (idempotent; process-wide).
///
/// The order is the bindings' order, which is also the registration order
/// of the subsystems' printer rules.
pub fn install_all() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // Extension families (bela_core::ext) before any object is built.
        bela_evalf::install();
        bela_logic::install();
        bela_sets::install();
        bela_special::install();
        bela_codegen::install();
        bela_simplify::install();
        bela_physics::install();
        bela_tensor::install();
        bela_concrete::install(); // Sum.doit and Product.doit
        bela_geometry::install();
        bela_series::install();
        bela_polys_factor::install();
        bela_polytools::install();
        bela_stats::install();
        bela_vector::install();
        bela_parsing::sympy::install();
        bela_core::ext::by_name::register(parser_call);
        bela_assumptions::install();
        bela_matrix::install();
        bela_matrices::install();
        bela_solvers::install();
        bela_ode::install();
        bela_integrals::install();
        bela_rubi::install(); // the first method of integrate
        bela_substitution::install(); // the second one
    });
}

/// A shared table call from the parser. `None` means the table does not
/// serve the name; an operation error must never fall through to another
/// implementation.
pub type TableByName = fn(
    &bela_core::Context,
    &str,
    &[bela_core::Expr],
    &[(&str, bela_core::Expr)],
) -> Option<bela_core::Result<Option<bela_core::Expr>>>;

static TABLE_BY_NAME: std::sync::OnceLock<TableByName> = std::sync::OnceLock::new();

/// Install the table adapter when linking a frontend with `bela-native`.
/// The engine cannot depend on the table: some operations use the engine.
pub fn install_table_by_name(call: TableByName) {
    let _ = TABLE_BY_NAME.set(call);
}

fn parser_call(
    c: &bela_core::Context,
    name: &str,
    args: &[bela_core::Expr],
    kwargs: &[(&str, bela_core::Expr)],
) -> bela_core::Result<Option<bela_core::Expr>> {
    TABLE_BY_NAME
        .get()
        .and_then(|call| call(c, name, args, kwargs))
        .unwrap_or_else(|| bela_api::call(c, name, args, kwargs))
}
