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

/// `__new__(cls, name, manifold, **kwargs)`
pub static PATCH_DUNDER_NEW: Op = Op::method(
    "Patch.__new__",
    "sympy.diffgeom.diffgeom.Patch.__new__",
    "Patch",
    &[
        pos("cls", Ty::Any),
        pos("name", Ty::Any),
        pos("manifold", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    patch_dunder_new,
)
.staticmethod()
.borrow_objects();

fn patch_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = model::name_argument(c, &a.value(1))?;
    let owner = model::make(c, Role::Patch, a.value(0), vec![name, a.value(2)])?;
    let manifold = attr::get(c, &owner, "manifold")?;
    let patches = attr::get(c, &manifold, "patches")?;
    model::append(c, patches, owner.clone())?;
    attr::set(
        c,
        &owner,
        "coord_systems",
        model::deprecated(c, false, model::COORD_SYSTEMS)?,
    )?;
    Ok(owner)
}

crate::register_ops! {
    PATCH_DUNDER_NEW,
}
