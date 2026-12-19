//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::RootContext;
pub(crate) use crate::RootContextInternal;
pub use crate::analytic::AnalyticContext;
pub(crate) use crate::analytic::AnalyticContextInternal;
pub use crate::calculus::CalculusContext;
pub(crate) use crate::calculus::CalculusContextInternal;
pub use crate::decompose::DecomposeContext;
pub(crate) use crate::decompose::DecomposeContextInternal;
pub use crate::definite::DefiniteContext;
pub(crate) use crate::definite::DefiniteContextInternal;
pub use crate::det::DetContext;
pub(crate) use crate::det::DetContextInternal;
pub use crate::dm::DmContext;
pub(crate) use crate::dm::DmContextInternal;
pub use crate::dm::power::DmPowerContext;
pub use crate::dm::symbolic::DmSymbolicContext;
pub(crate) use crate::dm::symbolic::DmSymbolicContextInternal;
pub use crate::eigen::EigenContext;
pub use crate::eigen_mpmath::EigenMpmathContext;
pub(crate) use crate::eigen_mpmath::EigenMpmathContextInternal;
pub use crate::functions::FunctionsContext;
pub(crate) use crate::functions::FunctionsContextInternal;
pub use crate::graph::GraphContext;
pub use crate::householder::HouseholderContext;
pub(crate) use crate::householder::HouseholderContextInternal;
pub use crate::jordan::JordanContext;
pub(crate) use crate::jordan::JordanContextInternal;
pub use crate::permanent::PermanentContext;
pub use crate::policy::PolicyContext;
pub(crate) use crate::policy::PolicyContextInternal;
pub use crate::predicates::PredicatesContext;
pub use crate::pyops::PyopsContext;
pub(crate) use crate::pyops::PyopsContextInternal;
pub(crate) use crate::qr_witness::QrWitnessContextInternal;
pub use crate::reduce::ReduceContext;
pub(crate) use crate::reduce::ReduceContextInternal;
pub use crate::rref_dm::RrefDmContext;
pub(crate) use crate::rref_dm::RrefDmContextInternal;
pub use crate::solve::SolveContext;
pub(crate) use crate::solve::SolveContextInternal;
pub use crate::sparse::SparseContext;
pub(crate) use crate::sparse::SparseContextInternal;
pub use crate::vectors::VectorsContext;
