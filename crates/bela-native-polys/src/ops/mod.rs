//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub(crate) use bela_native_base::ops::{find, methods_of};

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

pub(crate) mod basic {
    pub static EVALF: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("EvalfMixin.evalf");
    pub static MATCH: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("Basic.match");
}
pub(crate) mod symbols {
    pub static SYMBOLS: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("symbols");
}
pub(crate) mod core {
    pub static SYMPIFY: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("sympify");
}
