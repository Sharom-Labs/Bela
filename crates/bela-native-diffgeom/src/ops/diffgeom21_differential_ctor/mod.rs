//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_diffgeom::Role;

/// `__new__(cls, form_field)`
pub static DIFFERENTIAL_DUNDER_NEW: Op = Op::method(
    "Differential.__new__",
    "sympy.diffgeom.diffgeom.Differential.__new__",
    "Differential",
    &[pos("cls", Ty::Any), pos("form_field", Ty::Any)],
    Ty::Any,
    differential_dunder_new,
)
.staticmethod()
.borrow_objects();

fn differential_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let form = a.value(1);
    if c.truthy(&super::diffgeom21_orders::call(
        c,
        true,
        vec![form.clone()],
    )?)? {
        return Err(bela_core::Error::InvalidArgument(
            "A vector field was supplied as an argument to Differential.".into(),
        )
        .into());
    }
    let class = model::resolve(c, "Differential")?;
    if c.host.instance_of(&form, &class)? {
        return Ok(Value::Expr(c.core.integer(0)));
    }
    let owner = model::make(c, Role::Differential, a.value(0), vec![form.clone()])?;
    crate::object::attr::set(c, &owner, "_form_field", form)?;
    Ok(owner)
}

crate::register_ops! {
    DIFFERENTIAL_DUNDER_NEW,
}
