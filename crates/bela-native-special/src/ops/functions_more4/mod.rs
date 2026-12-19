//! Further function helpers using existing shared conversions.
use crate::{
    Value,
    bind::bind,
    op::{Op, Ty, pos},
};
static AS_INT: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("as_int");
pub static INTLIKE: Op = Op::function(
    "intlike",
    "sympy.functions.special.gamma_functions.intlike",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |c, a| {
        let op = &AS_INT;
        match op.run(
            c,
            &bind::<String>(op, vec![a.value(0), Value::Bool(false)], vec![])?,
        ) {
            Ok(_) => Ok(Value::Bool(true)),
            Err(e)
                if crate::exception_class(&e) == Some("ValueError")
                    || matches!(&e, crate::error::NativeError::Core(bela_core::Error::Foreign(f))
                    if f.kind() == bela_core::foreign::ExceptionKind::Value) =>
            {
                Ok(Value::Bool(false))
            }
            Err(e) => Err(e),
        }
    },
);
