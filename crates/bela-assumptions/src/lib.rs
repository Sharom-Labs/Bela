//! The new-style assumptions of `sympy.assumptions` (`Q`, `ask`,
//! `refine`). The predicates, their handlers and the fact registries are
//! Python classes (`python/sympy_bela/assumptions/`), as users extend them; the
//! inference over the encoded facts runs here.
//!
//! - [`facts`]: the single-fact lookup table of `facts.py`
//!   (`single_fact_lookup`, which `ask_generated.get_known_facts_dict`
//!   caches in SymPy).
//! - the predicates of `Q` and their expressions are the kernel's
//!   [`crate::predicate`] (constructions and printers name them).
//! - [`cnf`]: `CNF.to_CNF` with the composite predicates decomposed, and
//!   the encoding for the SAT solver.
//! - [`ask`]: `ask`, and the evaluation of applied predicates.
//! - [`handlers`]: the handlers of the predicates, by subject.
//! - [`relational`]: the binary relations and `is_eq`, `is_ge`, ... under
//!   assumptions.
//! - [`satask`] and [`sathandlers`]: `ask` by satisfiability, with the
//!   facts about the classes of expressions.
//! - [`lra_satask`]: `ask` for linear inequalities, with the LRA theory
//!   solver of `logic::lra`.
//! - [`refine`]: the `refine` function.
//!
//! Old-fact compilation and the specialist compatibility bridge, staged for assumptions.
//! The kernel keeps deduction, precompiled tables and assume::facts(e).

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod ask;
pub mod cnf;
#[doc(hidden)]
pub mod decision;
mod dialect;
pub mod facts;
mod generated_facts;
pub mod handlers;
mod install;
pub mod lra_satask;
pub mod memo;
#[cfg(test)]
mod range_witness_tests;
pub mod refine;
mod refine_matrices;
pub mod relational;
pub mod satask;
pub mod sathandlers;
#[cfg(any(test, feature = "shadow-reference"))]
#[doc(hidden)]
pub mod shadow_reference;

pub use install::install;

pub mod slim_sv1_cnf;
pub mod slim_sv1_predicates;
pub mod slim_t1;

// From the kernel's `old_facts_payload` module.
mod old_fact_handlers;
pub mod old_facts;
#[cfg(test)]
mod specialist_tests;

/// Install the specialist compatibility bridge; F1 supplies class fact algorithms.
pub fn install_old_facts() {
    crate::ext::old_facts::register_specialist_fact(old_fact_handlers::gamma_family);
}

#[cfg(test)]
mod test_support;
