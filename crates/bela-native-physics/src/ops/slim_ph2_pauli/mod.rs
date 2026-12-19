//! Pauli view policy shared by both frontends; immutable symbols own state.
use crate::op::{Lit, Ty, opt, pos};
use crate::{Op, Value};
use bela_core::Error;
use bela_physics::{pauli_parts, prelude::*};

pub static VIEW: Op = Op::function(
    "_pauli",
    "sympy_bela._runtime._pauli",
    &[
        pos("name", Ty::Str),
        pos("sigma", Ty::Any),
        opt("other", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "name")?;
        let sigma = c.convert(&a.value(1))?;
        if matches!(name.as_str(), "i" | "label") {
            let (index, label) =
                pauli_parts(&sigma).ok_or_else(|| Error::Type("not a Pauli symbol".into()))?;
            return Ok(if name == "i" {
                Value::int(index as i64)
            } else {
                Value::str(&label)
            });
        }
        if !matches!(name.as_str(), "mul" | "power") {
            return Err(Error::InvalidArgument(name).into());
        }
        let other = a.value(2);
        if other.is_none() {
            return Err(Error::Type("missing operand".into()).into());
        }
        let other = c.convert(&other)?;
        let result = if name == "mul" {
            c.core.pauli_mul(&sigma, &other)?
        } else {
            c.core.pauli_power(&sigma, &other)
        };
        Ok(result.map(Value::Expr).unwrap_or(Value::None))
    },
);
crate::register_ops! { VIEW, }
