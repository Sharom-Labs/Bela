//! Geometry method/function shapes reuse the existing GArg/GVal engine codec.
use super::geometry::invoke;
use crate::op::{Lit, kwonly, opt, pos, varargs, varkw};
use crate::{Op, Ty};
macro_rules! method {($id:ident,$owner:literal,$home:literal,$name:literal,$engine:literal,$style:literal,[$($p:expr),*] $(,$modifier:ident)?)=>{
 pub static $id:Op=Op::method(concat!($owner,".",$name),$home,$owner,&[$($p),*],Ty::Any,|c,a|invoke(c,a,$engine,$style))$(.$modifier())?;
};}
macro_rules! function {($id:ident,$home:literal,$name:literal,$engine:literal,[$($p:expr),*])=>{
 pub static $id:Op=Op::function($name,$home,&[$($p),*],Ty::Any,|c,a|invoke(c,a,$engine,"all"));
};}
function!(
    INTERSECTION,
    "sympy.geometry.util.intersection",
    "geometry.intersection",
    "intersection_fn",
    [
        varargs("entities", Ty::Any),
        kwonly("pairwise", Ty::Any, Lit::Bool(false)),
        varkw("kwargs")
    ]
);
method!(
    GEOMETRYENTITY_ENCLOSES,
    "GeometryEntity",
    "sympy.geometry.entity.GeometryEntity.encloses",
    "encloses",
    "encloses",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    PLANE_ANGLE_BETWEEN,
    "Plane",
    "sympy.geometry.plane.Plane.angle_between",
    "angle_between",
    "angle_between",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    PLANE_PROJECTION,
    "Plane",
    "sympy.geometry.plane.Plane.projection",
    "projection",
    "projection",
    "first",
    [pos("self", Ty::Any), pos("pt", Ty::Any)]
);
method!(
    PLANE_INTERSECTION,
    "Plane",
    "sympy.geometry.plane.Plane.intersection",
    "intersection",
    "intersection",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    GEOMETRYENTITY_EQUALS,
    "GeometryEntity",
    "sympy.geometry.entity.GeometryEntity.equals",
    "equals",
    "equals",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
function!(
    IDIFF,
    "sympy.geometry.util.idiff",
    "geometry.idiff",
    "idiff",
    [
        pos("eq", Ty::Any),
        pos("y", Ty::Any),
        pos("x", Ty::Any),
        opt("n", Ty::Any, Lit::Int(1))
    ]
);
method!(
    CIRCLE_INTERSECTION,
    "Circle",
    "sympy.geometry.ellipse.Circle.intersection",
    "intersection",
    "intersection",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    PLANE_EQUALS,
    "Plane",
    "sympy.geometry.plane.Plane.equals",
    "equals",
    "equals",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    PARABOLA_INTERSECTION,
    "Parabola",
    "sympy.geometry.parabola.Parabola.intersection",
    "intersection",
    "intersection",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    POLYGON_INTERSECTION,
    "Polygon",
    "sympy.geometry.polygon.Polygon.intersection",
    "intersection",
    "intersection",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    POLYGON_DISTANCE,
    "Polygon",
    "sympy.geometry.polygon.Polygon.distance",
    "distance",
    "distance",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    PLANE_DISTANCE,
    "Plane",
    "sympy.geometry.plane.Plane.distance",
    "distance",
    "distance",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
method!(
    LINE3D_EQUATION,
    "Line3D",
    "sympy.geometry.line.Line3D.equation",
    "equation",
    "equation",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::Str("x")),
        opt("y", Ty::Any, Lit::Str("y")),
        opt("z", Ty::Any, Lit::Str("z"))
    ]
);
method!(
    PLANE_PERPENDICULAR_PLANE,
    "Plane",
    "sympy.geometry.plane.Plane.perpendicular_plane",
    "perpendicular_plane",
    "perpendicular_plane",
    "first",
    [pos("self", Ty::Any), varargs("pts", Ty::Any)]
);
method!(
    CIRCLE_SCALE,
    "Circle",
    "sympy.geometry.ellipse.Circle.scale",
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
    CURVE_ROTATE,
    "Curve",
    "sympy.geometry.curve.Curve.rotate",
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
    POLYGON_ENCLOSES_POINT,
    "Polygon",
    "sympy.geometry.polygon.Polygon.encloses_point",
    "encloses_point",
    "encloses_point",
    "first",
    [pos("self", Ty::Any), pos("p", Ty::Any)]
);
function!(
    CENTROID,
    "sympy.geometry.util.centroid",
    "geometry.centroid",
    "centroid",
    [varargs("args", Ty::Any)]
);
function!(
    CONVEX_HULL,
    "sympy.geometry.util.convex_hull",
    "geometry.convex_hull",
    "convex_hull",
    [
        varargs("args", Ty::Any),
        kwonly("polygon", Ty::Any, Lit::Bool(true))
    ]
);
method!(
    CURVE_ARBITRARY_POINT,
    "Curve",
    "sympy.geometry.curve.Curve.arbitrary_point",
    "arbitrary_point",
    "arbitrary_point",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    POLYGON_ARBITRARY_POINT,
    "Polygon",
    "sympy.geometry.polygon.Polygon.arbitrary_point",
    "arbitrary_point",
    "arbitrary_point",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    GEOMETRYENTITY_SCALE,
    "GeometryEntity",
    "sympy.geometry.entity.GeometryEntity.scale",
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
    GEOMETRYENTITY_ROTATE,
    "GeometryEntity",
    "sympy.geometry.entity.GeometryEntity.rotate",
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
    ELLIPSE_SECTION_MODULUS,
    "Ellipse",
    "sympy.geometry.ellipse.Ellipse.section_modulus",
    "section_modulus",
    "section_modulus",
    "first",
    [pos("self", Ty::Any), opt("point", Ty::Any, Lit::None)]
);
method!(
    GEOMETRYENTITY_REFLECT,
    "GeometryEntity",
    "sympy.geometry.entity.GeometryEntity.reflect",
    "reflect",
    "reflect",
    "first",
    [pos("self", Ty::Any), pos("line", Ty::Any)]
);
method!(
    GEOMETRYENTITY_TRANSLATE,
    "GeometryEntity",
    "sympy.geometry.entity.GeometryEntity.translate",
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
    POLYGON_FIRST_MOMENT_OF_AREA,
    "Polygon",
    "sympy.geometry.polygon.Polygon.first_moment_of_area",
    "first_moment_of_area",
    "first_moment_of_area",
    "first",
    [pos("self", Ty::Any), opt("point", Ty::Any, Lit::None)]
);
method!(
    POLYGON_SECTION_MODULUS,
    "Polygon",
    "sympy.geometry.polygon.Polygon.section_modulus",
    "section_modulus",
    "section_modulus",
    "first",
    [pos("self", Ty::Any), opt("point", Ty::Any, Lit::None)]
);
method!(
    TRIANGLE_IS_EQUILATERAL,
    "Triangle",
    "sympy.geometry.polygon.Triangle.is_equilateral",
    "is_equilateral",
    "is_equilateral",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    PLANE_ARBITRARY_POINT,
    "Plane",
    "sympy.geometry.plane.Plane.arbitrary_point",
    "arbitrary_point",
    "arbitrary_point",
    "first",
    [
        pos("self", Ty::Any),
        opt("u", Ty::Any, Lit::None),
        opt("v", Ty::Any, Lit::None)
    ]
);
method!(
    GEOMETRYENTITY_PARAMETER_VALUE,
    "GeometryEntity",
    "sympy.geometry.entity.GeometryEntity.parameter_value",
    "parameter_value",
    "parameter_value",
    "first",
    [
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("t", Ty::Any)
    ]
);
method!(
    CURVE_TRANSLATE,
    "Curve",
    "sympy.geometry.curve.Curve.translate",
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
    PLANE_IS_PERPENDICULAR,
    "Plane",
    "sympy.geometry.plane.Plane.is_perpendicular",
    "is_perpendicular",
    "is_perpendicular",
    "first",
    [pos("self", Ty::Any), pos("l", Ty::Any)]
);
method!(
    POLYGON_CUT_SECTION,
    "Polygon",
    "sympy.geometry.polygon.Polygon.cut_section",
    "cut_section",
    "cut_section",
    "first",
    [pos("self", Ty::Any), pos("line", Ty::Any)]
);
method!(
    POLYGON_IS_CONVEX,
    "Polygon",
    "sympy.geometry.polygon.Polygon.is_convex",
    "is_convex",
    "is_convex",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    POLYGON_SECOND_MOMENT_OF_AREA,
    "Polygon",
    "sympy.geometry.polygon.Polygon.second_moment_of_area",
    "second_moment_of_area",
    "second_moment_of_area",
    "first",
    [pos("self", Ty::Any), opt("point", Ty::Any, Lit::None)]
);
function!(
    ARE_COPLANAR,
    "sympy.geometry.util.are_coplanar",
    "geometry.are_coplanar",
    "are_coplanar",
    [varargs("e", Ty::Any)]
);
function!(
    FARTHEST_POINTS,
    "sympy.geometry.util.farthest_points",
    "geometry.farthest_points",
    "farthest_points",
    [varargs("args", Ty::Any)]
);
method!(
    PLANE_PARAMETER_VALUE,
    "Plane",
    "sympy.geometry.plane.Plane.parameter_value",
    "parameter_value",
    "parameter_value",
    "first",
    [
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("u", Ty::Any),
        opt("v", Ty::Any, Lit::None)
    ]
);
method!(
    POLYGON_PARAMETER_VALUE,
    "Polygon",
    "sympy.geometry.polygon.Polygon.parameter_value",
    "parameter_value",
    "parameter_value",
    "first",
    [
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("t", Ty::Any)
    ]
);
method!(
    CIRCLE_REFLECT,
    "Circle",
    "sympy.geometry.ellipse.Circle.reflect",
    "reflect",
    "reflect",
    "first",
    [pos("self", Ty::Any), pos("line", Ty::Any)]
);
method!(
    PLANE_PROJECTION_LINE,
    "Plane",
    "sympy.geometry.plane.Plane.projection_line",
    "projection_line",
    "projection_line",
    "first",
    [pos("self", Ty::Any), pos("line", Ty::Any)]
);
method!(
    CURVE_SCALE,
    "Curve",
    "sympy.geometry.curve.Curve.scale",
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
    ELLIPSE_POLAR_SECOND_MOMENT_OF_AREA,
    "Ellipse",
    "sympy.geometry.ellipse.Ellipse.polar_second_moment_of_area",
    "polar_second_moment_of_area",
    "polar_second_moment_of_area",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    POLYGON_POLAR_SECOND_MOMENT_OF_AREA,
    "Polygon",
    "sympy.geometry.polygon.Polygon.polar_second_moment_of_area",
    "polar_second_moment_of_area",
    "polar_second_moment_of_area",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    CIRCLE_EQUATION,
    "Circle",
    "sympy.geometry.ellipse.Circle.equation",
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
    PLANE_ARE_CONCURRENT,
    "Plane",
    "sympy.geometry.plane.Plane.are_concurrent",
    "are_concurrent",
    "Plane.are_concurrent",
    "all",
    [varargs("planes", Ty::Any)],
    staticmethod
);
method!(
    PLANE_IS_COPLANAR,
    "Plane",
    "sympy.geometry.plane.Plane.is_coplanar",
    "is_coplanar",
    "is_coplanar",
    "first",
    [pos("self", Ty::Any), pos("o", Ty::Any)]
);
function!(
    ARE_SIMILAR,
    "sympy.geometry.util.are_similar",
    "geometry.are_similar",
    "are_similar",
    [pos("e1", Ty::Any), pos("e2", Ty::Any)]
);
method!(
    PARABOLA_EQUATION,
    "Parabola",
    "sympy.geometry.parabola.Parabola.equation",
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
    PLANE_EQUATION,
    "Plane",
    "sympy.geometry.plane.Plane.equation",
    "equation",
    "equation",
    "first",
    [
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::None),
        opt("y", Ty::Any, Lit::None),
        opt("z", Ty::Any, Lit::None)
    ]
);
method!(
    CURVE_PLOT_INTERVAL,
    "Curve",
    "sympy.geometry.curve.Curve.plot_interval",
    "plot_interval",
    "plot_interval",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
method!(
    POLYGON_BISECTORS,
    "Polygon",
    "sympy.geometry.polygon.Polygon.bisectors",
    "bisectors",
    "bisectors",
    "first",
    [pos("p", Ty::Any), opt("prec", Ty::Any, Lit::None)]
);
method!(
    TRIANGLE_BISECTORS,
    "Triangle",
    "sympy.geometry.polygon.Triangle.bisectors",
    "bisectors",
    "bisectors",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    TRIANGLE_IS_ISOSCELES,
    "Triangle",
    "sympy.geometry.polygon.Triangle.is_isosceles",
    "is_isosceles",
    "is_isosceles",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    TRIANGLE_IS_RIGHT,
    "Triangle",
    "sympy.geometry.polygon.Triangle.is_right",
    "is_right",
    "is_right",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    TRIANGLE_IS_SCALENE,
    "Triangle",
    "sympy.geometry.polygon.Triangle.is_scalene",
    "is_scalene",
    "is_scalene",
    "first",
    [pos("self", Ty::Any)]
);
method!(
    PLANE_IS_PARALLEL,
    "Plane",
    "sympy.geometry.plane.Plane.is_parallel",
    "is_parallel",
    "is_parallel",
    "first",
    [pos("self", Ty::Any), pos("l", Ty::Any)]
);
function!(
    TRANSLATE,
    "sympy.geometry.entity.translate",
    "geometry.translate",
    "translate_matrix",
    [pos("x", Ty::Any), pos("y", Ty::Any)]
);
method!(
    TRIANGLE_IS_SIMILAR,
    "Triangle",
    "sympy.geometry.polygon.Triangle.is_similar",
    "is_similar",
    "is_similar",
    "first",
    [pos("t1", Ty::Any), pos("t2", Ty::Any)]
);
function!(
    CLOSEST_POINTS,
    "sympy.geometry.util.closest_points",
    "geometry.closest_points",
    "closest_points",
    [varargs("args", Ty::Any)]
);
function!(
    FIND,
    "sympy.geometry.util.find",
    "geometry.find",
    "find",
    [pos("x", Ty::Any), pos("equation", Ty::Any)]
);
method!(
    PLANE_PERPENDICULAR_LINE,
    "Plane",
    "sympy.geometry.plane.Plane.perpendicular_line",
    "perpendicular_line",
    "perpendicular_line",
    "first",
    [pos("self", Ty::Any), pos("pt", Ty::Any)]
);
method!(
    POLYGON_PLOT_INTERVAL,
    "Polygon",
    "sympy.geometry.polygon.Polygon.plot_interval",
    "plot_interval",
    "plot_interval",
    "first",
    [
        pos("self", Ty::Any),
        opt("parameter", Ty::Any, Lit::Str("t"))
    ]
);
function!(
    ROTATE,
    "sympy.geometry.entity.rotate",
    "geometry.rotate",
    "rotate_matrix",
    [pos("th", Ty::Any)]
);
function!(
    SCALE,
    "sympy.geometry.entity.scale",
    "geometry.scale",
    "scale_matrix",
    [
        pos("x", Ty::Any),
        pos("y", Ty::Any),
        opt("pt", Ty::Any, Lit::None)
    ]
);
method!(
    PLANE_PARALLEL_PLANE,
    "Plane",
    "sympy.geometry.plane.Plane.parallel_plane",
    "parallel_plane",
    "parallel_plane",
    "first",
    [pos("self", Ty::Any), pos("pt", Ty::Any)]
);
function!(
    RAD,
    "sympy.geometry.polygon.rad",
    "geometry.rad",
    "rad",
    [pos("d", Ty::Any)]
);
function!(
    DEG,
    "sympy.geometry.polygon.deg",
    "geometry.deg",
    "deg",
    [pos("r", Ty::Any)]
);
