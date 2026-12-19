//! Borrow the genuine entry-operation descriptors without an area cycle.
//! No operations or kernels are registered by this module.
use bela_native_base::operation_ref::OperationRef;

pub static SIMPLIFY: OperationRef = OperationRef::new("simplify");
pub static TRIGSIMP: OperationRef = OperationRef::new("trigsimp");
pub static EXPR_DIFF: OperationRef = OperationRef::new("Expr.diff");
pub static EXPR_LIMIT: OperationRef = OperationRef::new("Expr.limit");
pub static REFINE: OperationRef = OperationRef::new("refine");
