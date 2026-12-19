//! C math macro dictionary from the existing engine table.
use crate::Value;
use crate::op::{Op, Ty};

pub static MATH_MACROS: Op = Op::function(
    "get_math_macros",
    "sympy.printing.c.get_math_macros",
    &[],
    Ty::Any,
    |_, _| {
        Ok(Value::Dict(
            bela_code_printing::code::c::tables::math_macros()
                .into_iter()
                .map(|(expr, name)| (Value::Expr(expr), Value::Str(name.into())))
                .collect(),
        ))
    },
);
