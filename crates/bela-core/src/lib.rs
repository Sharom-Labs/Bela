//! bela expression engine: the expression DAG, interning, canonical
//! construction, traversal, differentiation and statistics.

// The workspace test fixtures compile the owner sources against this
// kernel instance (not a second copy of the kernel).
#[cfg(any(test, feature = "test-owners"))]
extern crate self as bela_core;
#[cfg(any(test, feature = "test-owners"))]
#[path = "runtime/test_owners.rs"]
mod test_owners;

pub mod assume;
#[doc(hidden)]
pub mod build;
pub mod calculus;
#[path = "runtime/containers.rs"]
pub mod containers;
#[path = "runtime/cpython/mod.rs"]
pub mod cpython;
#[path = "objects/defined_function.rs"]
pub mod defined_function;
#[path = "dag/diff.rs"]
pub mod diff;
pub mod dimension;
pub mod display;
#[doc(hidden)]
#[path = "error/mod.rs"]
pub mod error;
#[path = "runtime/error_text.rs"]
pub mod error_text;
#[path = "dag/eval.rs"]
pub mod eval;
#[doc(hidden)]
pub mod expr;
pub mod ext;
#[path = "objects/function.rs"]
pub mod function;
#[path = "dag/hash.rs"]
pub mod hash;
pub mod indexed;
#[doc(hidden)]
#[path = "number/integer_conversion.rs"]
pub mod integer_conversion;
pub mod integration;
#[path = "runtime/interrupt.rs"]
pub mod interrupt;
#[doc(hidden)]
#[path = "objects/kind.rs"]
pub mod kind;
#[path = "objects/kwargs.rs"]
pub mod kwargs;
#[path = "objects/lambda.rs"]
pub mod lambda;
/// Lazy dense algorithm imports used by permanent kernel code.
#[path = "node_support/matrix_algorithms.rs"]
pub mod matrix_algorithms;
/// Explicit matrix data retained by the kernel.
pub mod matrix_data;
/// Explicit immutable matrix node layout and conversions.
#[path = "node_support/matrix_node.rs"]
pub mod matrix_node;
pub mod native_names;
pub mod native_roots;
pub mod symbol_scripts;

#[path = "number/mod.rs"]
pub mod number;
#[path = "number/numeric.rs"]
pub mod numeric;
#[doc(hidden)]
#[path = "objects/opaque.rs"]
pub mod opaque;
#[doc(hidden)]
#[path = "expr/ops.rs"]
pub mod ops;
pub mod order;
pub mod par;
#[path = "runtime/parameters.rs"]
pub mod parameters;
#[path = "objects/predicate.rs"]
pub mod predicate;
#[path = "expr/pure.rs"]
pub mod pure;
#[path = "python_hash/mod.rs"]
pub mod python_hash;
pub use python_hash as pyset;
#[path = "node_support/ordinal_node.rs"]
mod ordinal_node;
#[path = "dag/per_node.rs"]
pub mod per_node;
pub mod raw;
#[path = "runtime/recursion.rs"]
pub mod recursion;
pub mod rewrite;
#[path = "node_support/set_node.rs"]
pub mod set_node;
#[path = "node_support/shape.rs"]
pub mod shape;
#[path = "objects/special.rs"]
pub mod special;
#[path = "dag/stats.rs"]
pub mod stats;
#[path = "dag/subs.rs"]
pub mod subs;
#[path = "dag/traverse.rs"]
pub mod traverse;
#[path = "runtime/unwind.rs"]
pub mod unwind;
pub mod vector_class;

pub use build::ARGUMENT_INDEX_ERROR;
#[path = "node_support/boolean_support.rs"]
pub mod boolean_support;
pub use bela_ntheory::combinatorial::count as comb_count;
pub use build::evalf::{
    Chop, EvalfDictOptions, EvalfError, EvalfOptions, EvalfParts, EvalfQuad, chop_absolute_size,
    chop_relative_size, dps_to_prec, prec_to_dps, relative_accuracy_loss,
};
pub use build::expand::Hints;
pub use build::factors::Factors;
pub use build::is_comparable;
pub use build::logic::logic_kind;
pub use build::matching::{Repl, has_matcher, truthy};
pub use build::memo_epoch;
pub use build::simplification_options as build_nsimplify;
pub use orthopoly_data::OrthoKind;
#[path = "node_support/orthopoly_data.rs"]
pub mod orthopoly_data;
pub use bela_mp;
pub use build::power_options as build_powsimp;
pub use build::predicates as build_predicates;
pub use build::series;
pub use build::simplify_settings as build_simplify;
pub use build::sqrtdenest as build_sqrtdenest;
pub use build::symbol_names;
pub use build::{AssocSignature, AssocSignatureKey};
pub use build::{Constant, EqualsValue};
pub use build::{defer_error, take_deferred_error, take_pending_error};
pub use build::{divide_raises, set_divide_raises};
pub use error::{Error, Result, foreign};
pub use expr::{
    Compound, Context, Expr, Func, Node, Options, Special, Symbol, WeakExpr, WildProperty,
    WildSpec, dummy_count, set_dummy_count,
};
pub use ext::polys::{is_poly_node, is_pure_poly_node};
pub use number::{Float, Integer, Number, Rational};

/// The bela version, shared by every crate and binding.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Empty every cache: the memos [`clear_memos`] empties and the CRootOf
/// interval and quadrature caches. The memos are bounded and keep their nodes
/// alive. Counting nodes through the C API only clears calling-thread memos;
/// releasing a C context does not invalidate caches.
pub fn clear_caches() {
    clear_memos();
    ext::polys::clear_installed_caches();
    bela_mp::quadrature::clear_node_caches();
}

static NAME_RELEASE_HOOK: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Install the host's collection of unreachable values (the Python binding
/// runs `gc.collect()`). A contended name runs it before retrying, so a value
/// held only by a reference cycle the host hasn't collected yet doesn't keep
/// its name: whether a declaration conflicts must not depend on when the
/// host last collected garbage.
pub fn install_name_release_hook(hook: fn()) {
    let _ = NAME_RELEASE_HOOK.set(hook);
}

/// Run the host's collection of unreachable values, if one is installed.
pub(crate) fn release_unreachable_names() {
    if let Some(hook) = NAME_RELEASE_HOOK.get() {
        hook();
    }
}

/// SymPy's `clear_cache()`: empty the construction and series memos. Like
/// SymPy's, it keeps the CRootOf interval caches (`_reals_cache` and
/// `_complexes_cache` are not `cacheit` caches; `CRootOf.clear_cache()`
/// empties them).
pub fn clear_memos() {
    series::clear_cache();
}

// Staged subsystem module, removed by the phase-2 series peel.
// Phase-2 residual algorithms: moved to their existing owner at apply.
// Phase-2 staging, removed when the rewrite normal-form payload peels.

// Phase-2 staging for the special-function rewrite recipes.
