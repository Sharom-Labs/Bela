//! bela-engine integration tests, one module per former test file, linked
//! as one binary (a link per file dominated test build time and disk).
//! Files that need a fresh process (absent providers, process-wide
//! hooks, panic hooks, `process::exit`, tooling-named harnesses) stay
//! separate binaries in `tests/`.
//! Every module here installs the whole engine (`bela_engine::install_all`,
//! process-wide); `class_residuals`, which installs nothing, stays separate.
mod calculus_prep;
mod context_scopes;
mod derivative_series_remainder;
mod equals_unknown_failure;
mod f1_e1_functions;
mod f1_factorial_domain;
mod f1_old_fact_bridge;
mod inexact_coefficient_factor;
mod inverse_composition_master;
mod jacobian;
#[path = "kernel/kernel_build.rs"]
mod kernel_build;
#[path = "kernel/kernel_calculus.rs"]
mod kernel_calculus;
#[path = "kernel/kernel_matrix.rs"]
mod kernel_matrix;
#[path = "kernel/kernel_order.rs"]
mod kernel_order;
#[path = "kernel/kernel_polys.rs"]
mod kernel_polys;
#[path = "kernel/kernel_sets.rs"]
mod kernel_sets;
mod lra_ask_soundness;
mod monotonicity_master;
mod native_formal_coeff;
mod orthobool;
mod phase2_atan_continuity_jumps;
mod phase2_installed_regressions;
mod phase2_leaves;
mod phase2_poly_kernel_hooks;
mod pole_equality;
mod polynomial_cancellation;
mod polysfinal;
mod range_supremum;
mod rewrite_phase2;
mod s1_residual;
mod series_phase2;
mod sparse_factorization;
mod sympy_parsing;
mod tanh_real_nonzero;
mod zero_product_finiteness;
