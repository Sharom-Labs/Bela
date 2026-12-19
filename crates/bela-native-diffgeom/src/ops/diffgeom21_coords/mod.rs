//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `coords(self, sys=None)`
pub static POINT_COORDS: Op = Op::method(
    "DiffgeomPoint.coords",
    "sympy.diffgeom.diffgeom.Point.coords",
    "DiffgeomPoint",
    &[pos("self", Ty::Any), opt("sys", Ty::Any, Lit::None)],
    Ty::Any,
    point_coords,
)
.borrow_objects();

fn point_coords(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.same_object(&a.value(1), &Value::None) {
        return attr::get(c, &a.value(0), "_coords");
    }
    let system = attr::get(c, &a.value(0), "_coord_sys")?;
    let coords = attr::get(c, &a.value(0), "_coords")?;
    attr::call(c, &system, "transform", vec![a.value(1), coords])
}

crate::register_ops! {
    POINT_COORDS,
}
