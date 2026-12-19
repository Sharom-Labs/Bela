//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::ask::AskContext;
pub(crate) use crate::ask::AskContextInternal;
pub use crate::cnf::CnfContext;
pub(crate) use crate::cnf::CnfContextInternal;
pub use crate::facts::FactsContext;
pub(crate) use crate::facts::FactsContextInternal;
pub use crate::lra_satask::LraSataskContext;
pub(crate) use crate::lra_satask::LraSataskContextInternal;
pub use crate::refine::RefineContext;
pub use crate::relational::RelationalContext;
pub(crate) use crate::relational::RelationalContextInternal;
pub use crate::satask::SataskContext;
pub use crate::sathandlers::SathandlersContext;
pub(crate) use crate::sathandlers::SathandlersContextInternal;
