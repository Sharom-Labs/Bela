//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `point(self, coords)`
pub static COORDSYSTEM_POINT: Op = Op::method(
    "CoordSystem.point",
    "sympy.diffgeom.diffgeom.CoordSystem.point",
    "CoordSystem",
    &[pos("self", Ty::Any), pos("coords", Ty::Any)],
    Ty::Any,
    coordsystem_point,
)
.borrow_objects();

fn coordsystem_point(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    model::construct(c, "Point", vec![a.value(0), a.value(1)])
}

/// `point_to_coords(self, point)`
pub static COORDSYSTEM_POINT_TO_COORDS: Op = Op::method(
    "CoordSystem.point_to_coords",
    "sympy.diffgeom.diffgeom.CoordSystem.point_to_coords",
    "CoordSystem",
    &[pos("self", Ty::Any), pos("point", Ty::Any)],
    Ty::Any,
    coordsystem_point_to_coords,
)
.borrow_objects();

fn coordsystem_point_to_coords(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &a.value(1), "coords", vec![a.value(0)])
}

crate::register_ops! {
    COORDSYSTEM_POINT,
    COORDSYSTEM_POINT_TO_COORDS,
}
