//! Geometry constructors and module functions over the native geometry API.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Context, Expr, Node, Result, Special};
use crate::{Kwargs, arity};
use bela_geometry::GArg;
use bela_geometry::GVal;
use bela_geometry::GeomClass;
#[allow(unused_imports)]
use bela_geometry::prelude::*;

pub(crate) const NAMES: &[&str] = &[
    "Circle",
    "Curve",
    "Ellipse",
    "GeometryEntity",
    "Line",
    "Line2D",
    "Line3D",
    "LinearEntity",
    "LinearEntity2D",
    "LinearEntity3D",
    "Parabola",
    "Plane",
    "Point",
    "Point2D",
    "Point3D",
    "Polygon",
    "Ray",
    "Ray2D",
    "Ray3D",
    "RegularPolygon",
    "Segment",
    "Segment2D",
    "Segment3D",
    "Triangle",
    "are_coplanar",
    "are_similar",
    "centroid",
    "closest_points",
    "convex_hull",
    "farthest_points",
    "intersection",
];

fn argument(e: &Expr) -> GArg {
    match e.node() {
        Node::Compound(Compound::Tuple, a) => GArg::Seq(a.iter().map(argument).collect()),
        Node::Special(Special::True) => GArg::Bool(true),
        Node::Special(Special::False) => GArg::Bool(false),
        _ => GArg::Expr(e.clone()),
    }
}

pub(crate) fn value(c: &Context, v: GVal) -> Result<Option<Expr>> {
    let required = |v| {
        value(c, v)?
            .ok_or_else(|| crate::Error::Unsupported("None nested in a geometry result".into()))
    };
    Ok(Some(match v {
        GVal::None => return Ok(None),
        GVal::Expr(e) => e,
        GVal::Bool(b) => c.boolean(b),
        GVal::Int(i) => c.integer(i),
        GVal::Str(s) => c.symbol(&s),
        GVal::Matrix(m) => bela_core::matrix_node::from_matrix(c, &m),
        GVal::List(v) | GVal::Tuple(v) => {
            c.tuple(&v.into_iter().map(required).collect::<Result<Vec<_>>>()?)?
        }
        GVal::Set(v) => c.finite_set(
            v.into_iter().map(required).collect::<Result<Vec<_>>>()?,
            true,
        )?,
        GVal::Dict(v) => c.pairs_tuple(
            v.into_iter()
                .map(|(a, b)| Ok((required(a)?, required(b)?)))
                .collect::<Result<Vec<_>>>()?,
        )?,
    }))
}

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Option<Expr>>> {
    if !NAMES.contains(&name) {
        return Ok(None);
    }
    if name == "are_similar" {
        arity(name, args, 2, 2)?;
    }
    let args: Vec<GArg> = args.iter().map(argument).collect();
    let mut kwargs = Vec::new();
    let accepted = accepted_keywords(name);
    for &key in accepted {
        let Some(e) = kw.opt_expr(key) else {
            continue;
        };
        let v = if key == "on_morph" {
            GArg::Str(crate::display::to_str(&e))
        } else {
            argument(&e)
        };
        kwargs.push((key.to_string(), v));
    }
    if GeomClass::from_name(name).is_some() {
        return Ok(Some(Some(c.geom_new(name, &args, &kwargs)?)));
    }
    let name = if name == "intersection" {
        "intersection_fn"
    } else {
        name
    };
    Ok(Some(value(
        c,
        c.geom_call(name, &GArg::None, &args, &kwargs, None)?,
    )?))
}

pub(crate) fn accepted_keywords(name: &str) -> &'static [&'static str] {
    match name {
        "Point" | "Point2D" | "Point3D" => &["dim", "evaluate", "on_morph"],
        "Line" | "Line2D" => &["p1", "pt", "slope"],
        "Line3D" | "Ray3D" => &["p1", "pt", "direction_ratio"],
        "Ray" | "Ray2D" => &["p1", "p2", "pt", "angle"],
        "Segment" | "Segment2D" | "Segment3D" => &["p1", "p2"],
        "Ellipse" => &["center", "hradius", "vradius", "eccentricity"],
        "Circle" => &["evaluate", "x", "y"],
        "Polygon" => &["n", "evaluate"],
        "RegularPolygon" => &["c", "r", "n", "rot", "evaluate"],
        "Triangle" => &["sss", "sas", "asa", "evaluate"],
        "Plane" => &["p1", "a", "b", "normal_vector", "evaluate"],
        "Curve" => &["function", "limits"],
        "Parabola" => &["focus", "directrix"],
        "intersection" => &["pairwise"],
        "convex_hull" => &["polygon"],
        _ => &[],
    }
}
