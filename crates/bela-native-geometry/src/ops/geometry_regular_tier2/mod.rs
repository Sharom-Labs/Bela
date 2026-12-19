//! Shared-table operations of `sympy.geometry.polygon` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `encloses_point(self, p)`
pub static REGULARPOLYGON_ENCLOSES_POINT: Op = Op::method(
    "RegularPolygon.encloses_point",
    "sympy.geometry.polygon.RegularPolygon.encloses_point",
    "RegularPolygon",
    &[pos("self", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    regularpolygon_encloses_point,
)
.borrow_objects();

fn regularpolygon_encloses_point(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    invoke_current(c, a, "encloses_point")
}

crate::register_ops! {
    REGULARPOLYGON_ENCLOSES_POINT,
    REGULARPOLYGON_SCALE,
    REGULARPOLYGON_ROTATE,
    REGULARPOLYGON_REFLECT,
}

/// `scale(self, x=1, y=1, pt=None)`
pub static REGULARPOLYGON_SCALE: Op = Op::method(
    "RegularPolygon.scale",
    "sympy.geometry.polygon.RegularPolygon.scale",
    "RegularPolygon",
    &[
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Int(1)),
        opt("y", Ty::Any, Lit::Int(1)),
        opt("pt", Ty::Any, Lit::None),
    ],
    Ty::Any,
    regularpolygon_scale,
)
.borrow_objects();

fn regularpolygon_scale(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    invoke_current(c, a, "scale")
}

/// `rotate(self, angle, pt=None)`
pub static REGULARPOLYGON_ROTATE: Op = Op::method(
    "RegularPolygon.rotate",
    "sympy.geometry.polygon.RegularPolygon.rotate",
    "RegularPolygon",
    &[
        pos("self", Ty::Any),
        pos("angle", Ty::Any),
        opt("pt", Ty::Any, Lit::None),
    ],
    Ty::Any,
    regularpolygon_rotate,
)
.borrow_objects();

fn regularpolygon_rotate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    invoke_current(c, a, "rotate")
}

/// `reflect(self, line)`
pub static REGULARPOLYGON_REFLECT: Op = Op::method(
    "RegularPolygon.reflect",
    "sympy.geometry.polygon.RegularPolygon.reflect",
    "RegularPolygon",
    &[pos("self", Ty::Any), pos("line", Ty::Any)],
    Ty::Any,
    regularpolygon_reflect,
)
.borrow_objects();

fn regularpolygon_reflect(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_geometry::GeomClass;
    use bela_geometry::class as geom_class;
    let line = a.value(1);
    let class = c.convert(&line).ok().as_ref().and_then(geom_class);
    if !matches!(
        class,
        Some(GeomClass::Line2D | GeomClass::Ray2D | GeomClass::Segment2D)
    ) {
        return Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'slope'",
            c.host.type_name(&line)
        ))
        .into());
    }
    invoke_current(c, a, "reflect")
}

/// Resolve the pre-existing mutable spin view before entering the geometry engine.
fn invoke_current(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let original = a.value(0);
    let current = c
        .host
        .optional_attribute(&original, "_spun")?
        .unwrap_or(original);
    let mut values = (0..a.op.params.len())
        .map(|i| a.value(i))
        .collect::<Vec<_>>();
    values[0] = current;
    let bound = crate::bind(a.op, values, std::iter::empty::<(&str, Value)>())?;
    super::geometry::invoke(c, &bound, name, "first")
}
