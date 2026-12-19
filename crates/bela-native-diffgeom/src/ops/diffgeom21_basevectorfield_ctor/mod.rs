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

/// `__new__(cls, coord_sys, index, **kwargs)`
pub static BASEVECTORFIELD_DUNDER_NEW: Op = Op::method(
    "BaseVectorField.__new__",
    "sympy.diffgeom.diffgeom.BaseVectorField.__new__",
    "BaseVectorField",
    &[
        pos("cls", Ty::Any),
        pos("coord_sys", Ty::Any),
        pos("index", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    basevectorfield_dunder_new,
)
.staticmethod()
.borrow_objects();

fn basevectorfield_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system = a.value(1);
    let index = model::sympified_argument(c, &a.value(2))?;
    let owner = model::make(
        c,
        Role::BaseVectorField,
        a.value(0),
        vec![system.clone(), index.clone()],
    )?;
    attr::set(c, &owner, "_coord_sys", system)?;
    attr::set(c, &owner, "_index", index)?;
    Ok(owner)
}

crate::register_ops! {
    BASEVECTORFIELD_DUNDER_NEW,
}
