//! Shared-table operations of `sympy.physics.biomechanics.curve` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Error;

/// `eval(cls)`
pub static CHARACTERISTICCURVEFUNCTION_EVAL: Op = Op::method(
    "CharacteristicCurveFunction.eval",
    "sympy.physics.biomechanics.curve.CharacteristicCurveFunction.eval",
    "CharacteristicCurveFunction",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    characteristiccurvefunction_eval,
)
.classmethod()
.borrow_objects();

pub fn characteristiccurvefunction_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = a.value(0);
    let name = if c.host.exports_containers() {
        crate::object::attr::get(c, &class, "__name__")?
    } else {
        match &class {
            Value::Class(name) => Value::str(name.rsplit('.').next().unwrap_or(name)),
            Value::ClassIdentity(class) => Value::Str(class.info()?.name),
            Value::Function(function) => Value::str(function.name()),
            _ => crate::object::attr::get(c, &class, "__name__")?,
        }
    };
    Err(Error::Type(format!(
        "Cannot directly instantiate {}, instances of characteristic curves must be of a concrete subclass.",
        c.host.repr(&name)?
    )).into())
}

crate::register_ops! {
    CHARACTERISTICCURVEFUNCTION_EVAL,
}
