//! Identity and pair shapes shared by vector/dyadic base classes.
use crate::{
    Op, Ty, Value,
    op::{Lit, opt, pos},
};

pub static NUMER_DENOM: Op = Op::method(
    "BasisDependent.as_numer_denom",
    "sympy.vector.basisdependent.BasisDependent.as_numer_denom",
    "BasisDependent",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Tuple(vec![
            a.value(0),
            Value::Expr(c.core.integer(1)),
        ]))
    },
)
.borrow_objects();

pub static COEFF_MUL: Op = Op::method(
    "BasisDependent.as_coeff_Mul",
    "sympy.vector.basisdependent.BasisDependent.as_coeff_Mul",
    "BasisDependent",
    &[
        pos("self", Ty::Any),
        opt("rational", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        Ok(Value::Tuple(vec![
            Value::Expr(c.core.integer(1)),
            a.value(0),
        ]))
    },
)
.borrow_objects();

pub static ZERO_NORMALIZE: Op = Op::method(
    "BasisDependentZero.normalize",
    "sympy.vector.basisdependent.BasisDependentZero.normalize",
    "BasisDependentZero",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |_c, a| Ok(a.value(0)),
)
.borrow_objects();
