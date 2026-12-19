//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Op, Ty, pos, varkw};
use crate::value::Value;
use bela_diffgeom::Role;

/// `__new__(cls, name, dim, **kwargs)`
pub static MANIFOLD_DUNDER_NEW: Op = Op::method(
    "Manifold.__new__",
    "sympy.diffgeom.diffgeom.Manifold.__new__",
    "Manifold",
    &[
        pos("cls", Ty::Any),
        pos("name", Ty::Any),
        pos("dim", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    manifold_dunder_new,
)
.staticmethod()
.borrow_objects();

fn manifold_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = model::name_argument(c, &a.value(1))?;
    let dim = Value::Expr(c.strict_sympify(&a.value(2))?);
    let owner = model::make(c, Role::Manifold, a.value(0), vec![name, dim])?;
    let patches = model::deprecated(c, false, model::PATCHES)?;
    attr::set(c, &owner, "patches", patches)?;
    Ok(owner)
}

crate::register_ops! {
    MANIFOLD_DUNDER_NEW,
}
