//! Geometry operations over the core's native entity expressions. The
//! descriptor is the public call contract; GArg/GVal are the engine codec.
#[allow(unused_imports)]
use bela_geometry::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

use std::sync::Arc;
use bela_core::Error;
use bela_geometry::GArg;
use bela_geometry::GVal;
use bela_geometry::NONE_RESULT;
use bela_geometry::take_warnings;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Kind, Lit, Op, Ty, opt, pos, varargs};
use crate::{MatrixClass, Value};

pub fn argument(ctx: &Ctx<'_>, value: &Value) -> Result<GArg> {
    super::slim_vc1_geometry::argument(ctx, value)
}

pub fn value(result: GVal) -> Value {
    match result {
        GVal::None => Value::None,
        GVal::Bool(b) => Value::Bool(b),
        GVal::Int(i) => Value::int(i),
        GVal::Str(s) => Value::str(&s),
        GVal::Expr(e) => Value::Expr(e),
        GVal::List(xs) => Value::List(xs.into_iter().map(value).collect()),
        GVal::Tuple(xs) => Value::Tuple(xs.into_iter().map(value).collect()),
        GVal::Set(xs) => Value::Set(xs.into_iter().map(value).collect()),
        GVal::Dict(xs) => Value::Dict(xs.into_iter().map(|(k, v)| (value(k), value(v))).collect()),
        GVal::Matrix(m) => matrix_owner::values::from_arc(Arc::new((m, MatrixClass::MutableDense))),
    }
}

/// `first`: the first argument is the engine receiver. `all`: the
/// engine takes no receiver (including Point's multi-point predicates).
/// `class`: a classmethod passes the receiver's class name, not its value.
pub fn invoke(ctx: &Ctx<'_>, args: &Args, name: &str, style: &str) -> Result<Value> {
    invoke_rng(ctx, args, name, style, None)
}
pub fn invoke_rng(
    ctx: &Ctx<'_>,
    args: &Args,
    name: &str,
    style: &str,
    rng: Option<&mut dyn bela_geometry::GeomRng>,
) -> Result<Value> {
    let mut positional = Vec::new();
    let mut keywords = Vec::new();
    let mut receiver = GArg::None;
    for (i, param) in args.op.params.iter().enumerate() {
        if i == 0 && style != "all" {
            let v = args.value(0);
            receiver = if style == "class" {
                GArg::Str(match v {
                    Value::Class(c) | Value::Str(c) => c.to_string(),
                    _ => ctx.host.to_str(&ctx.host.get_attr(&v, "__name__")?)?,
                })
            } else {
                argument(ctx, &v)?
            };
            continue;
        }
        match param.kind {
            Kind::Positional | Kind::PositionalOnly => {
                positional.push(argument(ctx, &args.value(i))?)
            }
            Kind::KeywordOnly => {
                keywords.push((param.name.to_string(), argument(ctx, &args.value(i))?))
            }
            Kind::VarArgs => {
                for v in &args.varargs {
                    positional.push(argument(ctx, v)?);
                }
            }
            Kind::VarKwargs => {
                for (k, v) in &args.varkw {
                    keywords.push((k.clone(), argument(ctx, v)?));
                }
            }
        }
    }
    let result = ctx
        .core
        .geom_call(name, &receiver, &positional, &keywords, rng);
    let warnings = take_warnings();
    if let Some(error) = bela_core::take_pending_error() {
        return Err(error.into());
    }
    for warning in warnings {
        // Native entry points add no Python frame: level one is the caller.
        ctx.host.warning("builtins", "UserWarning", &warning, 1)?;
    }
    match result {
        Ok(v) => Ok(value(v)),
        Err(Error::InvalidArgument(m)) if m == NONE_RESULT => Ok(Value::None),
        Err(e) => Err(e.into()),
    }
}

macro_rules! method {
    ($id:ident,$class:literal,$module:literal,$name:literal,$engine:literal,$style:literal,[$($p:expr),* $(,)?] $(,$modifier:ident)?) => {
        pub static $id: Op = Op::method(concat!($class,".",$name),
            concat!("sympy.geometry.",$module,".",$class,".",$name),$class,
            &[$($p),*],Ty::Any,|ctx,a| invoke(ctx,a,$engine,$style))$(.$modifier())?;
    };
}

// Descriptors below retain SymPy 1.14's signatures, not the old shells'.
method!(
    POINT_AFFINE_RANK,
    "Point",
    "point",
    "affine_rank",
    "Point.affine_rank",
    "all",
    [varargs("args", Ty::Any)],
    staticmethod
);
method!(
    POINT_ARE_COPLANAR,
    "Point",
    "point",
    "are_coplanar",
    "Point.are_coplanar",
    "class",
    [pos("cls", Ty::Any), varargs("points", Ty::Any)],
    classmethod
);
method!(
    POINT_DISTANCE,
    "Point",
    "point",
    "distance",
    "distance",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    POINT_DOT,
    "Point",
    "point",
    "dot",
    "dot",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    POINT_EQUALS,
    "Point",
    "point",
    "equals",
    "equals",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    POINT_INTERSECTION,
    "Point",
    "point",
    "intersection",
    "Point.intersection",
    "all",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    POINT_IS_COLLINEAR,
    "Point",
    "point",
    "is_collinear",
    "Point.is_collinear",
    "all",
    [pos("self", Ty::Any), varargs("args", Ty::Any)]
);
method!(
    POINT_IS_CONCYCLIC,
    "Point",
    "point",
    "is_concyclic",
    "Point.is_concyclic",
    "all",
    [pos("self", Ty::Any), varargs("args", Ty::Any)]
);
method!(
    POINT_IS_SCALAR_MULTIPLE,
    "Point",
    "point",
    "is_scalar_multiple",
    "is_scalar_multiple",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    POINT_MIDPOINT,
    "Point",
    "point",
    "midpoint",
    "midpoint",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    POINT_PROJECT,
    "Point",
    "point",
    "project",
    "Point.project",
    "all",
    [pos("a", Ty::Any), pos("b", Ty::Any)],
    staticmethod
);
method!(
    POINT_TAXICAB_DISTANCE,
    "Point",
    "point",
    "taxicab_distance",
    "taxicab_distance",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    POINT_CANBERRA_DISTANCE,
    "Point",
    "point",
    "canberra_distance",
    "canberra_distance",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    POINT2D_ROTATE,
    "Point2D",
    "point",
    "rotate",
    "rotate",
    "first",
    [
        pos("self", Ty::Any),
        pos("angle", Ty::Any),
        opt("pt", Ty::Any, Lit::None)
    ]
);
method!(
    POINT2D_SCALE,
    "Point2D",
    "point",
    "scale",
    "scale",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Int(1)),
        opt("y", Ty::Any, Lit::Int(1)),
        opt("pt", Ty::Any, Lit::None)
    ]
);
method!(
    POINT2D_TRANSFORM,
    "Point2D",
    "point",
    "transform",
    "transform",
    "first",
    [pos("self", Ty::Any), pos("matrix", Ty::Any)]
);
method!(
    POINT2D_TRANSLATE,
    "Point2D",
    "point",
    "translate",
    "translate",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Int(0)),
        opt("y", Ty::Any, Lit::Int(0))
    ]
);
method!(
    POINT3D_ARE_COLLINEAR,
    "Point3D",
    "point",
    "are_collinear",
    "Point.is_collinear",
    "all",
    [varargs("points", Ty::Any)],
    staticmethod
);
method!(
    POINT3D_DIRECTION_COSINE,
    "Point3D",
    "point",
    "direction_cosine",
    "direction_cosine",
    "first",
    [pos("self", Ty::Any), pos("point", Ty::Any)]
);
method!(
    POINT3D_DIRECTION_RATIO,
    "Point3D",
    "point",
    "direction_ratio",
    "direction_ratio",
    "first",
    [pos("self", Ty::Any), pos("point", Ty::Any)]
);
method!(
    POINT3D_INTERSECTION,
    "Point3D",
    "point",
    "intersection",
    "intersection",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    POINT3D_SCALE,
    "Point3D",
    "point",
    "scale",
    "scale",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Int(1)),
        opt("y", Ty::Any, Lit::Int(1)),
        opt("z", Ty::Any, Lit::Int(1)),
        opt("pt", Ty::Any, Lit::None)
    ]
);
method!(
    POINT3D_TRANSFORM,
    "Point3D",
    "point",
    "transform",
    "transform",
    "first",
    [pos("self", Ty::Any), pos("matrix", Ty::Any)]
);
method!(
    POINT3D_TRANSLATE,
    "Point3D",
    "point",
    "translate",
    "translate",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Int(0)),
        opt("y", Ty::Any, Lit::Int(0)),
        opt("z", Ty::Any, Lit::Int(0))
    ]
);
method!(
    LINEARENTITY_ANGLE_BETWEEN,
    "LinearEntity",
    "line",
    "angle_between",
    "LinearEntity.angle_between",
    "first",
    [pos("l1", Ty::Any), pos("l2", Ty::Any)]
);
method!(
    LINEARENTITY_SMALLEST_ANGLE_BETWEEN,
    "LinearEntity",
    "line",
    "smallest_angle_between",
    "LinearEntity.smallest_angle_between",
    "first",
    [pos("l1", Ty::Any), pos("l2", Ty::Any)]
);
method!(
    LINEARENTITY_ARBITRARY_POINT,
    "LinearEntity",
    "line",
    "arbitrary_point",
    "arbitrary_point",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    LINEARENTITY_ARE_CONCURRENT,
    "LinearEntity",
    "line",
    "are_concurrent",
    "LinearEntity.are_concurrent",
    "all",
    [varargs("lines", Ty::Any)],
    staticmethod
);
method!(
    LINEARENTITY_CONTAINS,
    "LinearEntity",
    "line",
    "contains",
    "contains",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINEARENTITY_INTERSECTION,
    "LinearEntity",
    "line",
    "intersection",
    "intersection",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINEARENTITY_IS_PARALLEL,
    "LinearEntity",
    "line",
    "is_parallel",
    "LinearEntity.is_parallel",
    "first",
    [pos("l1", Ty::Any), pos("l2", Ty::Any)]
);
method!(
    LINEARENTITY_IS_PERPENDICULAR,
    "LinearEntity",
    "line",
    "is_perpendicular",
    "LinearEntity.is_perpendicular",
    "first",
    [pos("l1", Ty::Any), pos("l2", Ty::Any)]
);
method!(
    LINEARENTITY_IS_SIMILAR,
    "LinearEntity",
    "line",
    "is_similar",
    "is_similar",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINEARENTITY_PARALLEL_LINE,
    "LinearEntity",
    "line",
    "parallel_line",
    "parallel_line",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    LINEARENTITY_PERPENDICULAR_LINE,
    "LinearEntity",
    "line",
    "perpendicular_line",
    "perpendicular_line",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    LINEARENTITY_PERPENDICULAR_SEGMENT,
    "LinearEntity",
    "line",
    "perpendicular_segment",
    "perpendicular_segment",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    LINEARENTITY_PROJECTION,
    "LinearEntity",
    "line",
    "projection",
    "projection",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINEARENTITY_BISECTORS,
    "LinearEntity",
    "line",
    "bisectors",
    "bisectors",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINE_CONTAINS,
    "Line",
    "line",
    "contains",
    "contains",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINE_DISTANCE,
    "Line",
    "line",
    "distance",
    "distance",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINE_EQUALS,
    "Line",
    "line",
    "equals",
    "equals",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    LINE_PLOT_INTERVAL,
    "Line",
    "line",
    "plot_interval",
    "plot_interval",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    RAY_CONTAINS,
    "Ray",
    "line",
    "contains",
    "contains",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    RAY_DISTANCE,
    "Ray",
    "line",
    "distance",
    "distance",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    RAY_EQUALS,
    "Ray",
    "line",
    "equals",
    "equals",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    RAY_PLOT_INTERVAL,
    "Ray",
    "line",
    "plot_interval",
    "plot_interval",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    SEGMENT_CONTAINS,
    "Segment",
    "line",
    "contains",
    "contains",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    SEGMENT_EQUALS,
    "Segment",
    "line",
    "equals",
    "equals",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    SEGMENT_DISTANCE,
    "Segment",
    "line",
    "distance",
    "distance",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    SEGMENT_PERPENDICULAR_BISECTOR,
    "Segment",
    "line",
    "perpendicular_bisector",
    "perpendicular_bisector",
    "first",
    [pos("self", Ty::Any), opt("p", Ty::Any, Lit::None)]
);
method!(
    SEGMENT_PLOT_INTERVAL,
    "Segment",
    "line",
    "plot_interval",
    "plot_interval",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    LINEARENTITY2D_PERPENDICULAR_LINE,
    "LinearEntity2D",
    "line",
    "perpendicular_line",
    "perpendicular_line",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    LINE2D_EQUATION,
    "Line2D",
    "line",
    "equation",
    "equation",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Str("x")),
        opt("y", Ty::Any, Lit::Str("y"))
    ]
);
method!(
    RAY2D_CLOSING_ANGLE,
    "Ray2D",
    "line",
    "closing_angle",
    "closing_angle",
    "first",
    [pos("r1", Ty::Any), pos("r2", Ty::Any)]
);
method!(
    LINE3D_DISTANCE,
    "Line3D",
    "line",
    "distance",
    "distance",
    "first",
    [pos("self", Ty::Any), pos("other", Ty::Any)]
);
method!(
    ELLIPSE_ARBITRARY_POINT,
    "Ellipse",
    "ellipse",
    "arbitrary_point",
    "arbitrary_point",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    ELLIPSE_ENCLOSES_POINT,
    "Ellipse",
    "ellipse",
    "encloses_point",
    "encloses_point",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    ELLIPSE_EQUATION,
    "Ellipse",
    "ellipse",
    "equation",
    "equation",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Str("x")),
        opt("y", Ty::Any, Lit::Str("y")),
        opt("_slope", Ty::Any, Lit::None)
    ]
);
method!(
    ELLIPSE_EVOLUTE,
    "Ellipse",
    "ellipse",
    "evolute",
    "evolute",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Str("x")),
        opt("y", Ty::Any, Lit::Str("y"))
    ]
);
method!(
    ELLIPSE_INTERSECTION,
    "Ellipse",
    "ellipse",
    "intersection",
    "intersection",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    ELLIPSE_IS_TANGENT,
    "Ellipse",
    "ellipse",
    "is_tangent",
    "is_tangent",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    ELLIPSE_NORMAL_LINES,
    "Ellipse",
    "ellipse",
    "normal_lines",
    "normal_lines",
    "first",
    [
        pos("self", Ty::Any),
        pos("p", Ty::Any),
        opt("prec", Ty::Any, Lit::None)
    ]
);
method!(
    ELLIPSE_AUXILIARY_CIRCLE,
    "Ellipse",
    "ellipse",
    "auxiliary_circle",
    "auxiliary_circle",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    ELLIPSE_DIRECTOR_CIRCLE,
    "Ellipse",
    "ellipse",
    "director_circle",
    "director_circle",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    ELLIPSE_PLOT_INTERVAL,
    "Ellipse",
    "ellipse",
    "plot_interval",
    "plot_interval",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    ELLIPSE_REFLECT,
    "Ellipse",
    "ellipse",
    "reflect",
    "reflect",
    "first",
    [pos("self", Ty::Any), pos("line", Ty::Any)]
);
method!(
    ELLIPSE_ROTATE,
    "Ellipse",
    "ellipse",
    "rotate",
    "rotate",
    "first",
    [
        pos("self", Ty::Any),
        opt("angle", Ty::Any, Lit::Int(0)),
        opt("pt", Ty::Any, Lit::None)
    ]
);
method!(
    ELLIPSE_SCALE,
    "Ellipse",
    "ellipse",
    "scale",
    "scale",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Int(1)),
        opt("y", Ty::Any, Lit::Int(1)),
        opt("pt", Ty::Any, Lit::None)
    ]
);
method!(
    ELLIPSE_TANGENT_LINES,
    "Ellipse",
    "ellipse",
    "tangent_lines",
    "tangent_lines",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
method!(
    ELLIPSE_SECOND_MOMENT_OF_AREA,
    "Ellipse",
    "ellipse",
    "second_moment_of_area",
    "second_moment_of_area",
    "first",
    [pos("self", Ty::Any), opt("point", Ty::Any, Lit::None)]
);
