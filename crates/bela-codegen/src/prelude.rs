//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::codegen_fns::CodegenFnsContext;
pub(crate) use crate::codegen_fns::CodegenFnsContextInternal;
pub use crate::cse_diff::CseDiffContext;
pub(crate) use crate::cse_diff::CseDiffContextInternal;
pub use crate::token::TokenContext;
pub(crate) use crate::token::TokenContextInternal;
pub use crate::types::TypesContext;
