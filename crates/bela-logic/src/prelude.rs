//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::boolalg::BoolalgContext;
pub(crate) use crate::boolalg::BoolalgContextInternal;
pub use crate::boolalg::anf::BoolalgAnfContext;
pub(crate) use crate::boolalg::anf::BoolalgAnfContextInternal;
pub use crate::boolalg::patterns::BoolalgPatternsContext;
pub use crate::boolalg::patterns::BoolalgPatternsContextInternal;
pub use crate::boolalg::qm::BoolalgQmContext;
pub use crate::boolalg::relational_atoms::BoolalgRelationalAtomsContextInternal;
pub use crate::boolmap::BoolmapContext;
pub(crate) use crate::boolmap::BoolmapContextInternal;
pub use crate::cnf::CnfContext;
pub use crate::lra::preprocess::LraPreprocessContext;
pub(crate) use crate::lra::preprocess::LraPreprocessContextInternal;
pub use crate::nnf::NnfContext;
pub(crate) use crate::nnf::NnfContextInternal;
pub use crate::sat::dpll_expr::SatDpllExprContext;
pub use crate::sat::encoded::SatEncodedContext;
pub(crate) use crate::sat::encoded::SatEncodedContextInternal;
