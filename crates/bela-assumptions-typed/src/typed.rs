//! Ordered sets for typed assumption refinements. These do not participate in
//! compatibility inference, nor do they assert facts about any expression.
//!
//! `RealSet` currently accepts rational bounds. The π-affine comparator
//! supplies fallible ordering for the later extension to nonrational bounds.

mod declaration;
mod exact_assessment;
mod exact_interval;
mod exact_part;
mod exact_real;
mod exact_real_set;
mod function_declaration;
mod pi_affine;
mod rational_relation;
mod real_set;
mod refinement;
mod sign_projection;
mod sort_projection;

pub use declaration::{
    declare_scripted_quantity_symbol, declare_scripted_symbol, declare_symbol, declare_symbols,
    domain_facts, native_symbol,
};
pub use exact_assessment::{ExactBoundAssessment, ExactBoundConstraint, ExactBoundDeferral};
pub use exact_interval::{ExactBound, ExactInterval};
pub use exact_part::ExactPart;
pub use exact_real::{ExactReal, ExactRealOrderError};
pub use exact_real_set::{CappedExactRealSet, ExactRealSet};
pub use function_declaration::{
    Convexity, FunctionDeclaration, FunctionFacts, Monotonicity, Regularity, RegularityBound,
    RegularityLevel, Symmetry, declaration_conditions,
};
pub use pi_affine::{PiAffine, PiComparisonError};
pub use rational_relation::RationalBoundAssessment;
pub use real_set::{Bound, CappedRealSet, IntegerSet, Parity, Part, RealSet};
pub use refinement::{EmptyRefinement, OrderedRefinement, OrderedSort, PossibleSigns};
pub use sign_projection::symbol_sign_refinement;
pub use sort_projection::{SymbolProjection, project_symbol};
