//! NumberSymbol's unimplemented interval contract deliberately returns None.
use crate::Value;
use crate::op::{Op, Ty, pos};
crate::register_ops! { APPROXIMATION, }
pub static APPROXIMATION: Op = Op::method(
    "NumberSymbol.approximation",
    "sympy.core.numbers.NumberSymbol.approximation",
    "NumberSymbol",
    &[pos("self", Ty::Any), pos("number_cls", Ty::Any)],
    Ty::Any,
    |_, _| Ok(Value::None),
)
.borrow_objects();
