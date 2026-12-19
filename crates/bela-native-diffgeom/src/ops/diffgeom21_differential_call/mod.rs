//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;

/// `__call__(self, *vector_fields)`
pub static DIFFERENTIAL_DUNDER_CALL: Op = Op::method(
    "Differential.__call__",
    "sympy.diffgeom.diffgeom.Differential.__call__",
    "Differential",
    &[pos("self", Ty::Any), varargs("vector_fields", Ty::Any)],
    Ty::Any,
    differential_dunder_call,
)
.borrow_objects();

fn differential_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let classes = model::classes();
    let field = model::node(c, &a.value(0))?;
    let mut args = Vec::new();
    for value in &a.varargs {
        args.push(if c.host.same_object(value, &Value::None) {
            None
        } else {
            Some(c.core.import(&c.sympify_expr(value)?)?)
        });
    }
    Ok(Value::Expr(
        bela_diffgeom::Dg::new(c.core, &classes).call(&field, &args)?,
    ))
}

crate::register_ops! {
    DIFFERENTIAL_DUNDER_CALL,
}
