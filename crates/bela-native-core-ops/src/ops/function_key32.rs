//! Shared-table operations of `sympy.core.function` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `class_key(cls)`
pub static FUNCTION_CLASS_KEY: Op = Op::method(
    "Function.class_key",
    "sympy.core.function.Function.class_key",
    "Function",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    function_class_key,
)
.classmethod()
.borrow_objects();

/// Project native class metadata or read the runtime class's live name.
fn class_name(c: &Ctx<'_>, class: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        if let Some(function) = c.host.function_reference(class)? {
            return Ok(Value::str(function.name()));
        }
        if matches!(class, Value::Class(name) if name.as_ref() == "Function") {
            return Ok(Value::str("Function"));
        }
    }
    crate::object::attr::get(c, class, "__name__")
}

/// Test unrestricted arity without treating a caller's type name as identity.
fn open_nargs(c: &Ctx<'_>, class: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        if let Some(function) = c.host.function_reference(class)? {
            return Ok(match function {
                bela_core::raw::FunctionRef::Builtin(function) => function.nargs().is_none(),
                bela_core::raw::FunctionRef::Head(head) => head.nargs().is_none(),
            });
        }
        if matches!(class, Value::Class(name) if name.as_ref() == "Function") {
            return Ok(true);
        }
    }
    let nargs = crate::object::attr::get(c, class, "nargs")?;
    c.host
        .instance_of(&nargs, &Value::Class("Naturals0".into()))
}

fn function_class_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = a.value(0);
    let name = class_name(c, &class)?;
    let ranks = Value::Dict(
        [
            ("exp", 10),
            ("log", 11),
            ("sin", 20),
            ("cos", 21),
            ("tan", 22),
            ("cot", 23),
            ("sinh", 30),
            ("cosh", 31),
            ("tanh", 32),
            ("coth", 33),
            ("conjugate", 40),
            ("re", 41),
            ("im", 42),
            ("arg", 43),
        ]
        .into_iter()
        .map(|(name, rank)| (Value::str(name), Value::int(rank)))
        .collect(),
    );
    let rank = match crate::object::slot::get_item(c, &ranks, &name) {
        Ok(rank) => rank,
        Err(error) if c.host.is_key_error(&error) => {
            Value::int(if open_nargs(c, &class)? { 0 } else { 10000 })
        }
        Err(error) => return Err(error),
    };
    Ok(Value::Tuple(vec![Value::int(4), rank, name]))
}

crate::register_ops! {
    FUNCTION_CLASS_KEY,
}
