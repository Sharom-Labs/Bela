//! Public lambda predicate, sharing the comprehension owner's exact protocol.
use crate::op::{Op, Ty, pos};

/// A Python FunctionType whose live __name__ is '<lambda>', not a symbolic
/// Lambda, builtin callable or an arbitrary object with a matching name.
pub static ISLAMBDA: Op = Op::function(
    "isLambda",
    "sympy.tensor.array.array_comprehension.isLambda",
    &[pos("v", Ty::Any)],
    Ty::Any,
    super::slim_te1_comprehension::IS_LAMBDA.kernel,
)
.borrow_objects();

crate::register_ops! { ISLAMBDA }
