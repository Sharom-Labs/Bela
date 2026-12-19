//! Local operations plus explicit imports from their owners.
//!
//! The facade discovers each area's own public modules directly; this module
//! imports only the foreign operations its implementations call.

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));

// Canonical descriptor readers for the former Base kernel-module callers.
mod basic {
    use crate::operation_ref::OperationRef;
    pub static SUBS: OperationRef = OperationRef::new("Basic.subs");
    pub static ATOMS: OperationRef = OperationRef::new("Basic.atoms");
}
mod expand {
    pub static EXPR_EXPAND: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("Expr.expand");
}
mod expr_coeff {
    pub static EXPR_COEFF: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("Expr.coeff");
}
mod recursive_call {
    pub static BASIC_RCALL: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("Basic.rcall");
}
