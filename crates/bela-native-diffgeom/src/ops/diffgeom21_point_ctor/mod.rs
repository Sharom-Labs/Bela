//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use bela_vector::prelude::*;

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Op, Ty, pos, varkw};
use crate::value::Value;
use bela_diffgeom::Role;

/// `__new__(cls, coord_sys, coords, **kwargs)`
pub static POINT_DUNDER_NEW: Op = Op::method(
    "DiffgeomPoint.__new__",
    "sympy.diffgeom.diffgeom.Point.__new__",
    "DiffgeomPoint",
    &[
        pos("cls", Ty::Any),
        pos("coord_sys", Ty::Any),
        pos("coords", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    point_dunder_new,
)
.staticmethod()
.borrow_objects();

fn point_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = model::matrix_input(c, &a.value(2))?;
    let node = c.core.matrix_arg(&matrix);
    let coords = if c.host.exports_containers() {
        let class = c.host.module_value(
            "sympy.matrices.immutable",
            "ImmutableDenseMatrix",
            Value::None,
        )?;
        if c.host.instance_of(&a.value(2), &class)? {
            a.value(2)
        } else {
            // Fresh immutable representation, without running a matrix math
            // constructor or reusing another Point's cached coordinate object.
            c.host.allocate_expression_class(&class, &node)?
        }
    } else {
        Value::Expr(node)
    };
    let owner = model::make(c, Role::Point, a.value(0), vec![a.value(1), coords.clone()])?;
    attr::set(c, &owner, "_coord_sys", a.value(1))?;
    attr::set(c, &owner, "_coords", coords)?;
    Ok(owner)
}

crate::register_ops! {
    POINT_DUNDER_NEW,
}
