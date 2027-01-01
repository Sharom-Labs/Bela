//! The methods and functions of `sympy.geometry` by name, for the
//! bindings: `geom_call(name, obj, args, kw)`, and the dispatch of the
//! methods every entity has (`intersection`, `distance`, `in`, ...).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use super::point::{OnMorph, PointKw};
use super::{
    GArg, GVal, GeomClass, GeomRng, Kw, class, is_geom, is_point, kwarg, kwarg_or_none,
    not_implemented, type_error, value_error,
};
use crate::error::{Error, Result};
use crate::expr::Expr;

use GeomClass as G;

/// Whether the class has a `distance` method.
pub(crate) fn has_distance(g: GeomClass) -> bool {
    g.is_point() || g.is_linear() || g.is_polygon() || g == G::Plane
}

fn ex(e: Expr) -> GVal {
    GVal::Expr(e)
}

fn dict(v: Vec<(Expr, Expr)>) -> GVal {
    GVal::Dict(v.into_iter().map(|(a, b)| (ex(a), ex(b))).collect())
}

fn set_of_pairs(v: Vec<(Expr, Expr)>) -> GVal {
    GVal::Set(
        v.into_iter()
            .map(|(a, b)| GVal::Tuple(vec![ex(a), ex(b)]))
            .collect(),
    )
}

/// Argument `i` (`GArg::None` if missing).
fn arg(args: &[GArg], i: usize) -> GArg {
    args.get(i).cloned().unwrap_or(GArg::None)
}

trait OrArg {
    fn or(self, other: &GArg) -> GArg;
}

impl OrArg for GArg {
    fn or(self, other: &GArg) -> GArg {
        if self.is_none() { other.clone() } else { self }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CallContext {
    /// `e.intersection(other)`.
    fn entity_intersection(&self, e: &Expr, other: &GArg) -> Result<Vec<Expr>>;
    /// `e.distance(other)`.
    fn entity_distance(&self, e: &Expr, other: &GArg) -> Result<Expr>;
    /// `other in e`.
    fn entity_contains(&self, e: &Expr, other: &GArg) -> Result<Option<bool>>;
    /// `e.arbitrary_point(parameter)`.
    fn entity_arbitrary_point(&self, e: &Expr, parameter: &GArg) -> Result<Expr>;
    /// `GeometryEntity.parameter_value(other, t)`.
    fn entity_parameter_value(&self, e: &Expr, other: &GArg, t: &Expr)
    -> Result<Vec<(Expr, Expr)>>;
    /// `e.bounds`.
    fn entity_bounds(&self, e: &Expr) -> Result<Vec<Expr>>;
    /// `e._svg(scale_factor, fill_color)`.
    fn entity_svg(&self, e: &Expr, scale_factor: f64, fill: &str) -> Result<String>;
    /// `e._repr_svg_()`: `None` when the bounds aren't finite numbers or
    /// the entity has no SVG.
    fn entity_repr_svg(&self, e: &Expr) -> Result<Option<String>>;
    /// A method or function of `sympy.geometry` by name. `obj` is the
    /// entity (or, for class methods and functions, the class name or the
    /// first argument).
    fn geom_call(
        &self,
        name: &str,
        obj: &GArg,
        args: &[GArg],
        kw: &Kw,
        rng: Option<&mut dyn GeomRng>,
    ) -> Result<GVal>;
    /// `cls(*args, **kwargs)` for a geometry class (by name).
    fn geom_new(&self, cls: &str, args: &[GArg], kw: &Kw) -> Result<Expr>;
}

impl CallContext for crate::Context {
    fn entity_intersection(&self, e: &Expr, other: &GArg) -> Result<Vec<Expr>> {
        match class(e).expect("entity") {
            g if g.is_point() => self.point_intersection(e, other),
            g if g.is_linear() => self.linear_intersection(e, other),
            G::Ellipse | G::Circle => self.ellipse_intersection(e, other),
            g if g.is_polygon() => self.polygon_intersection(e, other),
            G::Parabola => match other {
                GArg::Expr(o) => self.parabola_intersection(e, o),
                _ => Err(type_error("Wrong type of argument were put")),
            },
            G::Plane => self.plane_intersection(e, other),
            _ => Err(not_implemented("")),
        }
    }
    fn entity_distance(&self, e: &Expr, other: &GArg) -> Result<Expr> {
        match class(e).expect("entity") {
            g if g.is_point() => self.point_distance(e, other),
            g if g.is_linear() => self.linear_distance(e, other),
            g if g.is_polygon() => self.polygon_distance(e, other),
            G::Plane => self.plane_distance(e, other),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'distance'",
                crate::order::class_name(e)
            ))),
        }
    }
    fn entity_contains(&self, e: &Expr, other: &GArg) -> Result<Option<bool>> {
        let g = class(e).expect("entity");
        if g.is_linear() {
            return self.linear_contains(e, other).map(Some);
        }
        if g == G::Plane {
            return self.plane_contains(e, other).map(Some);
        }
        let GArg::Expr(o) = other else {
            return Ok(Some(false));
        };
        match g {
            G::Point2D | G::Point3D => Ok(Some(o == e)),
            G::Point => Ok(Some(e.args().contains(o))),
            G::Ellipse | G::Circle => self.ellipse_contains(e, o).map(Some),
            g if g.is_polygon() => self.polygon_contains(e, o).map(Some),
            _ => {
                if class(o) == Some(g) {
                    return Ok(Some(e == o));
                }
                Err(not_implemented(""))
            }
        }
    }
    fn entity_arbitrary_point(&self, e: &Expr, parameter: &GArg) -> Result<Expr> {
        match class(e).expect("entity") {
            g if g.is_linear() => self.linear_arbitrary_point(e, parameter),
            G::Ellipse | G::Circle => self.ellipse_arbitrary_point(e, parameter),
            g if g.is_polygon() => self.polygon_arbitrary_point(e, parameter),
            G::Curve => self.curve_arbitrary_point(e, parameter),
            G::Plane => self.plane_arbitrary_point(e, parameter, &GArg::None),
            _ => Err(Error::Attribute("arbitrary_point".into())),
        }
    }
    fn entity_parameter_value(
        &self,
        e: &Expr,
        other: &GArg,
        t: &Expr,
    ) -> Result<Vec<(Expr, Expr)>> {
        let g = class(e).expect("entity");
        if g.is_polygon() {
            return self.polygon_parameter_value(e, other, t);
        }
        let other = match other {
            GArg::Expr(o) if is_geom(o) => o.clone(),
            _ => self.to_point(other, Some(self.ambient_dimension(e)?))?,
        };
        if !is_point(&other) {
            return Err(value_error("other must be a point"));
        }
        let tt = self.real_dummy("entity_dummy");
        let ap = self.entity_arbitrary_point(e, &GArg::Expr(tt.clone()))?;
        let diff = self.psub(&ap, &other)?;
        let flags = bela_solvers::solve::SolveFlags {
            dict: true,
            ..Default::default()
        };
        let solved = self.solve(diff.args().to_vec(), false, vec![tt.clone()], true, flags);
        let sols = match solved.map_err(crate::unsolved)? {
            bela_solvers::solve::SolveOutput::Dicts(v) => v,
            _ => vec![],
        };
        if sols.is_empty() {
            return Err(value_error(format!(
                "Given point is not on {}",
                crate::order::class_name(e)
            )));
        }
        Ok(vec![(
            t.clone(),
            bela_solvers::solve::sol_get(&sols[0], &tt),
        )])
    }
    fn entity_bounds(&self, e: &Expr) -> Result<Vec<Expr>> {
        match class(e).expect("entity") {
            G::Point2D => Ok(vec![
                e.args()[0].clone(),
                e.args()[1].clone(),
                e.args()[0].clone(),
                e.args()[1].clone(),
            ]),
            g if g.is_a("LinearEntity2D") => self.linear_bounds(e),
            G::Ellipse | G::Circle => self.ellipse_bounds(e),
            g if g.is_polygon() => self.polygon_bounds(e),
            _ => Err(not_implemented("")),
        }
    }
    fn entity_svg(&self, e: &Expr, scale_factor: f64, fill: &str) -> Result<String> {
        match class(e).expect("entity") {
            G::Point2D | G::Point3D | G::Point => {
                let p = self.point_evalf(e, 15)?;
                let s = crate::display::to_str;
                Ok(format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\" />",
                    s(&p.args()[0]),
                    s(&p.args()[1]),
                    super::linear::methods::py_float(3.0 * scale_factor)
                ))
            }
            g if g.is_linear() => self.linear_svg(e, scale_factor, fill),
            G::Ellipse | G::Circle => self.ellipse_svg(e, scale_factor, fill),
            g if g.is_polygon() => self.polygon_svg(e, scale_factor, fill),
            _ => Err(not_implemented("")),
        }
    }
    fn entity_repr_svg(&self, e: &Expr) -> Result<Option<String>> {
        let b = match self.entity_bounds(e) {
            Ok(b) => b,
            Err(Error::NotImplemented(_) | Error::Type(_) | Error::RelationalTruth(_)) => {
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        if !b
            .iter()
            .all(|x| crate::assume::is_number(x) && crate::assume::facts(x).finite() == Some(true))
        {
            return Ok(None);
        }
        let f = |x: &Expr| -> Result<f64> {
            Ok(self
                .gevalf(x, 15)?
                .as_number()
                .map_or(f64::NAN, crate::Number::to_f64))
        };
        let (mut xmin, mut ymin, mut xmax, mut ymax) = (f(&b[0])?, f(&b[1])?, f(&b[2])?, f(&b[3])?);
        if xmin == xmax && ymin == ymax {
            xmin -= 0.5;
            ymin -= 0.5;
            xmax += 0.5;
            ymax += 0.5;
        } else {
            let expand = (xmax - xmin).max(ymax - ymin) * 0.1;
            xmin -= expand;
            ymin -= expand;
            xmax += expand;
            ymax += expand;
        }
        let (dx, dy) = (xmax - xmin, ymax - ymin);
        let width = dx.clamp(100.0, 300.0);
        let height = dy.clamp(100.0, 300.0);
        let scale = if width.max(height) == 0.0 {
            1.0
        } else {
            dx.max(dy) / width.max(height)
        };
        let svg = match self.entity_svg(e, scale, "#66cc99") {
            Ok(s) => s,
            Err(Error::NotImplemented(_) | Error::Type(_) | Error::RelationalTruth(_)) => {
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        let p = super::linear::methods::py_float;
        Ok(Some(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"\n            xmlns:xlink=\"http://www.w3.org/1999/xlink\"\n            width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\"\n            preserveAspectRatio=\"xMinYMin meet\">\n            <defs>\n                <marker id=\"markerCircle\" markerWidth=\"8\" markerHeight=\"8\"\n                    refx=\"5\" refy=\"5\" markerUnits=\"strokeWidth\">\n                    <circle cx=\"5\" cy=\"5\" r=\"1.5\" style=\"stroke: none; fill:#000000;\"/>\n                </marker>\n                <marker id=\"markerArrow\" markerWidth=\"13\" markerHeight=\"13\" refx=\"2\" refy=\"4\"\n                       orient=\"auto\" markerUnits=\"strokeWidth\">\n                    <path d=\"M2,2 L2,6 L6,4\" style=\"fill: #000000;\" />\n                </marker>\n                <marker id=\"markerReverseArrow\" markerWidth=\"13\" markerHeight=\"13\" refx=\"6\" refy=\"4\"\n                       orient=\"auto\" markerUnits=\"strokeWidth\">\n                    <path d=\"M6,2 L6,6 L2,4\" style=\"fill: #000000;\" />\n                </marker>\n            </defs><g transform=\"matrix(1,0,0,-1,0,{})\">{svg}</g></svg>",
            p(width),
            p(height),
            p(xmin),
            p(ymin),
            p(dx),
            p(dy),
            p(ymax + ymin)
        )))
    }
    fn geom_call(
        &self,
        name: &str,
        obj: &GArg,
        args: &[GArg],
        kw: &Kw,
        rng: Option<&mut dyn GeomRng>,
    ) -> Result<GVal> {
        // Unbound LinearEntity methods must validate *both* operands before
        // dispatch by receiver class, even for e.g. Line.is_parallel(Point, l).
        if let Some(method) = name.strip_prefix("LinearEntity.")
            && matches!(
                method,
                "angle_between" | "smallest_angle_between" | "is_parallel" | "is_perpendicular"
            )
        {
            let linear = |a: &GArg| match a {
                GArg::Expr(e) if class(e).is_some_and(GeomClass::is_linear) => Some(e.clone()),
                _ => None,
            };
            let (Some(l), Some(o)) = (linear(obj), linear(&arg(args, 0))) else {
                return Err(type_error("Must pass only LinearEntity objects"));
            };
            return Ok(match method {
                "is_parallel" => GVal::Bool(self.linear_is_parallel(&l, &o)?),
                "is_perpendicular" => self.linear_is_perpendicular(&l, &o)?.into(),
                _ => ex(self.linear_angle_between(&l, &o, method == "smallest_angle_between")?),
            });
        }
        // Module functions and class methods have no entity to work on.
        if !matches!(obj, GArg::Expr(e) if is_geom(e))
            && let Some(r) = self.geom_function(name, obj, args, kw)?
        {
            return Ok(r);
        }
        let GArg::Expr(e) = obj else {
            return Err(type_error(format!("{name}: not a geometric entity")));
        };
        let Some(g) = class(e) else {
            return Err(type_error(format!("{name}: not a geometric entity")));
        };
        if let Some(r) = self.geom_common(name, e, g, args, kw, rng)? {
            return Ok(r);
        }
        let r = if g.is_point() {
            self.geom_point_method(name, e, g, args)?
        } else if g.is_linear() {
            self.geom_linear_method(name, e, g, args)?
        } else if g.is_ellipse() {
            self.geom_ellipse_method(name, e, args)?
        } else if g.is_polygon() {
            self.geom_polygon_method(name, e, g, args)?
        } else {
            self.geom_other_method(name, e, g, args, kw)?
        };
        r.ok_or_else(|| {
            Error::Attribute(format!("'{}' object has no attribute '{name}'", g.name()))
        })
    }
    fn geom_new(&self, cls: &str, args: &[GArg], kw: &Kw) -> Result<Expr> {
        let named = |i: usize, name: &str| -> GArg {
            match args.get(i) {
                Some(x) => x.clone(),
                None => kwarg_or_none(kw, name),
            }
        };
        match cls {
            "Point" | "Point2D" | "Point3D" => {
                let mut pk = PointKw::default();
                if let Some(e) = kwarg(kw, "evaluate") {
                    pk.evaluate = Some(e.truthy());
                }
                if let Some(GArg::Expr(d)) = kwarg(kw, "dim") {
                    pk.dim = d.as_number().map(|n| n.to_f64() as usize);
                }
                if let Some(GArg::Str(s)) = kwarg(kw, "on_morph") {
                    pk.on_morph = OnMorph::from_name(s);
                }
                match cls {
                    "Point2D" => pk.dim = Some(2),
                    "Point3D" => pk.dim = Some(3),
                    _ => {}
                }
                self.gpoint_new(args, &pk)
            }
            "Line" => self.line_new(args, kw),
            "Line2D" => self.line2d_new(&named(0, "p1"), &named(1, "pt"), &named(2, "slope")),
            "Line3D" => self.line3d_new(
                &named(0, "p1"),
                &named(1, "pt"),
                &named(2, "direction_ratio"),
            ),
            "Ray" => self.ray_new(&named(0, "p1"), &named(1, "p2"), kw),
            "Ray2D" => self.ray2d_new(&named(0, "p1"), &named(1, "pt"), &named(2, "angle")),
            "Ray3D" => self.ray3d_new(
                &named(0, "p1"),
                &named(1, "pt"),
                &named(2, "direction_ratio"),
            ),
            "Segment" => self.segment_new(&named(0, "p1"), &named(1, "p2")),
            "Segment2D" => self.segment2d_new(&named(0, "p1"), &named(1, "p2")),
            "Segment3D" => self.segment3d_new(&named(0, "p1"), &named(1, "p2")),
            "Ellipse" => self.ellipse_new(
                &named(0, "center"),
                &named(1, "hradius"),
                &named(2, "vradius"),
                &named(3, "eccentricity"),
            ),
            "Circle" => self.circle_new(args, kw),
            "Polygon" => self.polygon_new(args, kw),
            "RegularPolygon" => self.regular_polygon_new(args, kw),
            "Triangle" => self.triangle_new(args, kw),
            "Curve" => self.curve_new(&named(0, "function"), &named(1, "limits")),
            "Parabola" => self.parabola_new(&named(0, "focus"), &named(1, "directrix")),
            "Plane" => self.plane_new(&named(0, "p1"), &named(1, "a"), &named(2, "b"), kw),
            "GeometryEntity" | "LinearEntity" | "LinearEntity2D" | "LinearEntity3D" => {
                let v = args
                    .iter()
                    .map(|x| self.sympify_arg(x))
                    .collect::<Result<Vec<_>>>()?;
                if cls == "GeometryEntity" {
                    return Ok(self.geom(G::GeometryEntity, v));
                }
                if v.len() != 2 {
                    return Err(type_error(format!("{cls} takes two points")));
                }
                let g = G::from_name(cls).unwrap_or(G::LinearEntity);
                self.linear_raw(g, &v[0], &v[1])
            }
            _ => Err(value_error(format!("unknown geometry class {cls:?}"))),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CallContextInternal {
    /// Argument `i` as an expression (`sympify`), `default` if missing.
    fn expr_arg(&self, args: &[GArg], i: usize, default: i64) -> Result<Expr>;
    /// Argument `i` as an entity (a point made of a sequence).
    fn entity_arg(&self, args: &[GArg], i: usize) -> Result<Expr>;
    /// The module functions and class methods.
    fn geom_function(&self, name: &str, obj: &GArg, args: &[GArg], kw: &Kw)
    -> Result<Option<GVal>>;
    /// The methods all entities have.
    fn geom_common(
        &self,
        name: &str,
        e: &Expr,
        g: GeomClass,
        args: &[GArg],
        kw: &Kw,
        rng: Option<&mut dyn GeomRng>,
    ) -> Result<Option<GVal>>;
    fn geom_point_method(
        &self,
        name: &str,
        p: &Expr,
        g: GeomClass,
        args: &[GArg],
    ) -> Result<Option<GVal>>;
    fn geom_linear_method(
        &self,
        name: &str,
        l: &Expr,
        g: GeomClass,
        args: &[GArg],
    ) -> Result<Option<GVal>>;
    fn geom_ellipse_method(&self, name: &str, e: &Expr, args: &[GArg]) -> Result<Option<GVal>>;
    fn geom_polygon_method(
        &self,
        name: &str,
        p: &Expr,
        g: GeomClass,
        args: &[GArg],
    ) -> Result<Option<GVal>>;
    fn geom_other_method(
        &self,
        name: &str,
        e: &Expr,
        g: GeomClass,
        args: &[GArg],
        kw: &Kw,
    ) -> Result<Option<GVal>>;
}

impl CallContextInternal for crate::Context {
    fn expr_arg(&self, args: &[GArg], i: usize, default: i64) -> Result<Expr> {
        match args.get(i) {
            None | Some(GArg::None) => Ok(self.integer(default)),
            Some(a) => self.sympify_arg(a),
        }
    }
    fn entity_arg(&self, args: &[GArg], i: usize) -> Result<Expr> {
        match args.get(i) {
            Some(GArg::Expr(e)) if is_geom(e) => Ok(e.clone()),
            Some(a) => self.to_point(a, None),
            None => Err(type_error("missing argument")),
        }
    }
    fn geom_function(
        &self,
        name: &str,
        obj: &GArg,
        args: &[GArg],
        kw: &Kw,
    ) -> Result<Option<GVal>> {
        let cls_dim = |o: &GArg| match o {
            GArg::Str(s) if s == "Point2D" => Some(2),
            GArg::Str(s) if s == "Point3D" => Some(3),
            _ => None,
        };
        let exprs = |v: &[GArg]| -> Result<Vec<Expr>> {
            v.iter()
                .map(|a| match a {
                    GArg::Expr(e) => Ok(e.clone()),
                    _ => self.to_point(a, None),
                })
                .collect()
        };
        Ok(Some(match name {
            "intersection_fn" => {
                let pairwise = kwarg(kw, "pairwise").is_some_and(GArg::truthy);
                GVal::list(self.geom_intersection(args, pairwise)?)
            }
            "convex_hull" => {
                let polygon = kwarg(kw, "polygon").is_none_or(GArg::truthy);
                self.convex_hull(args, polygon)?
            }
            "closest_points" => set_of_pairs(self.closest_points(args)?),
            "farthest_points" => set_of_pairs(self.farthest_points(args)?),
            "centroid" => self.geom_centroid(&exprs(args)?)?.map_or(GVal::None, ex),
            "are_coplanar" => GVal::Bool(self.geom_are_coplanar(&exprs(args)?)?),
            "are_similar" => {
                let v = exprs(args)?;
                GVal::Bool(self.geom_are_similar(&v[0], &v[1])?)
            }
            "_ordered_points" => {
                let items = super::point::seq_items(&arg(args, 0))
                    .ok_or_else(|| type_error("expecting a sequence"))?;
                GVal::tuple(self.ordered_points(&exprs(&items)?)?)
            }
            "idiff" => {
                let eq = self.sympify_arg(&arg(args, 0))?;
                let x = self.sympify_arg(&arg(args, 2))?;
                let n = match arg(args, 3) {
                    GArg::Expr(e) => e
                        .as_number()
                        .and_then(|n| n.to_f64().to_string().parse::<f64>().ok())
                        .map_or(1, |f| f as usize),
                    _ => 1,
                };
                ex(self.idiff(&eq, &arg(args, 1), &x, n)?)
            }
            "find" => {
                let eq = self.sympify_arg(&arg(args, 1))?;
                ex(self.find_symbol(&arg(args, 0), &eq)?)
            }
            "_asa" | "_sss" | "_sas" => {
                let v = (0..3)
                    .map(|i| self.sympify_arg(&arg(args, i)))
                    .collect::<Result<Vec<_>>>()?;
                ex(match name {
                    "_asa" => self.triangle_asa(&v[0], &v[1], &v[2])?,
                    "_sss" => self.triangle_sss(&v[0], &v[1], &v[2])?,
                    _ => self.triangle_sas(&v[0], &v[1], &v[2])?,
                })
            }
            "rad" => ex(self.geom_rad(&self.sympify_arg(&arg(args, 0))?)?),
            "deg" => ex(self.geom_deg(&self.sympify_arg(&arg(args, 0))?)?),
            "translate_matrix" => GVal::Matrix(self.geom_translate_matrix(
                &self.sympify_arg(&arg(args, 0))?,
                &self.sympify_arg(&arg(args, 1))?,
            )),
            "scale_matrix" => GVal::Matrix(self.geom_scale_matrix(
                &self.sympify_arg(&arg(args, 0))?,
                &self.sympify_arg(&arg(args, 1))?,
                &arg(args, 2),
            )?),
            "rotate_matrix" => {
                GVal::Matrix(self.geom_rotate_matrix(&self.sympify_arg(&arg(args, 0))?)?)
            }
            "Point.project" => ex(self.point_project(&arg(args, 0), &arg(args, 1))?),
            "Point.affine_rank" => GVal::Int(self.affine_rank_args(args)?),
            "Point.are_coplanar" => GVal::Bool(self.point_are_coplanar(args, cls_dim(obj))?),
            "Point._normalize_dimension" => {
                let pts = exprs(args)?;
                let dim = match kwarg(kw, "dim") {
                    Some(GArg::Expr(d)) => d.as_number().map(|n| n.to_f64() as usize),
                    _ => cls_dim(obj),
                };
                let on_morph = match kwarg(kw, "on_morph") {
                    Some(GArg::Str(s)) => Some(OnMorph::from_name(s)),
                    _ => None,
                };
                GVal::list(self.normalize_dimension(&pts, dim, on_morph)?)
            }
            "Point.is_collinear" => GVal::Bool(self.point_is_collinear(args)?),
            "Point.is_concyclic" => GVal::Bool(self.point_is_concyclic(args)?),
            "Point.intersection" => {
                let p = self.entity_arg(args, 0)?;
                GVal::list(self.point_intersection_as(&p, &arg(args, 1), false)?)
            }
            "LinearEntity.are_concurrent" => GVal::Bool(self.linear_are_concurrent(&exprs(args)?)?),
            "Plane.are_concurrent" => GVal::Bool(self.plane_are_concurrent(&exprs(args)?)?),
            "Polygon._is_clockwise" => {
                let v = exprs(args)?;
                GVal::Bool(self.is_clockwise(&v[0], &v[1], &v[2])?)
            }
            _ => return Ok(None),
        }))
    }
    fn geom_common(
        &self,
        name: &str,
        e: &Expr,
        g: GeomClass,
        args: &[GArg],
        kw: &Kw,
        rng: Option<&mut dyn GeomRng>,
    ) -> Result<Option<GVal>> {
        Ok(Some(match name {
            "ambient_dimension" => GVal::Int(self.ambient_dimension(e)? as i64),
            "intersection" => {
                if g.is_ellipse()
                    && let GArg::Expr(o) = &arg(args, 0)
                    && o == e
                {
                    return Ok(Some(ex(e.clone())));
                }
                GVal::list(self.entity_intersection(e, &arg(args, 0))?)
            }
            "distance" => {
                if !has_distance(g) {
                    return Ok(None);
                }
                ex(self.entity_distance(e, &arg(args, 0))?)
            }
            "__contains__" => self.entity_contains(e, &arg(args, 0))?.into(),
            "_contains" => {
                let o = arg(args, 0);
                if let GArg::Expr(s) = &o
                    && let Some(items) = self.finite_elements(s)
                    && matches!(
                        s.node(),
                        crate::expr::Node::Compound(crate::expr::Compound::FiniteSet, _)
                    )
                {
                    for i in items {
                        if self.entity_contains(e, &GArg::Expr(i))? != Some(true) {
                            return Ok(Some(GVal::Bool(false)));
                        }
                    }
                    return Ok(Some(GVal::Bool(true)));
                }
                self.entity_contains(e, &o)?.into()
            }
            "_repr_svg_" => match self.entity_repr_svg(e)? {
                Some(s) => GVal::Str(s),
                None => GVal::None,
            },
            "__cmp__" => {
                let o = self.entity_arg(args, 0)?;
                GVal::Int(self.geom_cmp(e, &o))
            }
            "__eq__" | "__ne__" => {
                let equal = match &arg(args, 0) {
                    GArg::Expr(o) if is_geom(o) => self.entity_eq(e, o)?,
                    _ => false,
                };
                GVal::Bool(if name == "__eq__" { equal } else { !equal })
            }
            "_hashable_content" => GVal::tuple(if g.is_polygon() && g != G::RegularPolygon {
                self.polygon_canonical(e)
            } else {
                e.args().to_vec()
            }),
            "rotate" => {
                let angle = self.expr_arg(args, 0, 0)?;
                ex(self.entity_rotate(e, &angle, &arg(args, 1))?)
            }
            "scale" if g != G::Point3D => {
                let x = self.expr_arg(args, 0, 1)?;
                let y = self.expr_arg(args, 1, 1)?;
                ex(self.entity_scale(e, &x, &y, &arg(args, 2))?)
            }
            "translate" if g != G::Point3D => {
                let x = self.expr_arg(args, 0, 0)?;
                let y = self.expr_arg(args, 1, 0)?;
                ex(self.entity_translate(e, &x, &y)?)
            }
            "reflect" => {
                let l = self.entity_arg(args, 0)?;
                ex(self.entity_reflect(e, &l)?)
            }
            "encloses" => {
                let o = self.entity_arg(args, 0)?;
                GVal::Bool(self.entity_encloses(e, &o)?)
            }
            "encloses_point" => self.entity_encloses_point(e, &arg(args, 0))?.into(),
            "equals" if !g.is_point() && !g.is_linear() && g != G::Plane => match &arg(args, 0) {
                GArg::Expr(o) => GVal::Bool(self.entity_eq(e, o)?),
                _ => GVal::Bool(false),
            },
            "is_similar" => GVal::Bool(self.entity_is_similar(e, &arg(args, 0))?),
            "parameter_value" if g != G::Plane => {
                let t = self.sympify_arg(&arg(args, 1))?;
                dict(self.entity_parameter_value(e, &arg(args, 0), &t)?)
            }
            "bounds" => GVal::tuple(self.entity_bounds(e)?),
            "length" => ex(self.entity_length(e)?),
            "evalf" => {
                let dps = match arg(args, 0) {
                    GArg::Expr(n) => n.as_number().map_or(15, |n| n.to_f64() as i64),
                    _ => 15,
                };
                ex(self.geom_evalf(e, dps)?)
            }
            "_svg" => {
                let sf = match arg(args, 0) {
                    GArg::Expr(n) => n.as_number().map_or(1.0, crate::Number::to_f64),
                    _ => 1.0,
                };
                let fill = match arg(args, 1) {
                    GArg::Str(s) => s,
                    _ => "#66cc99".into(),
                };
                GVal::Str(self.entity_svg(e, sf, &fill)?)
            }
            "random_point" => {
                let rng = rng.ok_or_else(|| type_error("random_point needs a generator"))?;
                ex(match g {
                    g if g.is_linear() => self.linear_random_point(e, rng)?,
                    G::Ellipse | G::Circle => self.ellipse_random_point(e, rng)?,
                    G::Plane => self.plane_random_point(e, rng)?,
                    _ => return Ok(None),
                })
            }
            "arbitrary_point" if g != G::Plane => {
                ex(self.entity_arbitrary_point(e, &arg(args, 0))?)
            }
            "plot_interval" => {
                let p = arg(args, 0);
                // The lines' and polygons' bounds are Python ints.
                let ints =
                    |t: Expr, a: i64, b: i64| GVal::List(vec![ex(t), GVal::Int(a), GVal::Int(b)]);
                match g {
                    g if g.is_linear() => {
                        let v = self.linear_plot_interval(e, &p)?;
                        let n = |x: &Expr| x.as_number().map_or(0, |n| n.to_f64() as i64);
                        ints(v[0].clone(), n(&v[1]), n(&v[2]))
                    }
                    G::Ellipse | G::Circle => GVal::list(self.ellipse_plot_interval(&p)?),
                    g if g.is_polygon() => ints(self.real_symbol(&p, "t")?, 0, 1),
                    G::Curve => GVal::list(self.curve_plot_interval(e, &p)?),
                    _ => return Ok(None),
                }
            }
            _ => {
                let _ = kw;
                return Ok(None);
            }
        }))
    }
    fn geom_point_method(
        &self,
        name: &str,
        p: &Expr,
        g: GeomClass,
        args: &[GArg],
    ) -> Result<Option<GVal>> {
        let a0 = arg(args, 0);
        Ok(Some(match name {
            "__add__" => ex(self.point_add(p, &a0)?),
            "__sub__" => ex(self.point_sub(p, &a0)?),
            "__mul__" => ex(self.point_mul_arg(p, &a0)?),
            "__truediv__" => ex(self.point_div(p, &self.sympify_arg(&a0)?)?),
            "__neg__" => ex(self.point_neg(p)?),
            "__abs__" => ex(self.point_abs(p)?),
            "dot" => ex(self.point_dot(p, &a0)?),
            "equals" => GVal::Bool(self.point_equals(p, &a0)?),
            "is_collinear" | "is_concyclic" => {
                let mut all = vec![GArg::Expr(p.clone())];
                all.extend(args.iter().cloned());
                GVal::Bool(if name == "is_collinear" {
                    self.point_is_collinear(&all)?
                } else {
                    self.point_is_concyclic(&all)?
                })
            }
            "is_scalar_multiple" => GVal::Bool(self.point_is_scalar_multiple(p, &a0)?),
            "is_zero" => self.point_is_zero(p).into(),
            "is_nonzero" => self.point_is_zero(p).map(|z| !z).into(),
            "midpoint" => ex(self.point_midpoint(p, &a0)?),
            "origin" => ex(self.point_origin(p)?),
            "orthogonal_direction" => ex(self.point_orthogonal_direction(p)?),
            "taxicab_distance" => ex(self.point_taxicab_distance(p, &a0)?),
            "canberra_distance" => ex(self.point_canberra_distance(p, &a0)?),
            "unit" => ex(self.point_unit(p)?),
            "transform" if g != G::Point => ex(self.point_transform(p, &a0)?),
            "direction_ratio" | "direction_cosine" if g == G::Point3D => {
                let q = match &a0 {
                    GArg::Expr(q) if is_point(q) => q.clone(),
                    _ => self.to_point(&a0, Some(3))?,
                };
                GVal::list(if name == "direction_ratio" {
                    self.point_direction_ratio(p, &q)?
                } else {
                    self.point_direction_cosine(p, &q)?
                })
            }
            "scale" if g == G::Point3D => {
                let x = self.expr_arg(args, 0, 1)?;
                let y = self.expr_arg(args, 1, 1)?;
                let z = self.expr_arg(args, 2, 1)?;
                ex(self.point3d_scale(p, [&x, &y, &z], &arg(args, 3))?)
            }
            "translate" if g == G::Point3D => {
                let x = self.expr_arg(args, 0, 0)?;
                let y = self.expr_arg(args, 1, 0)?;
                let z = self.expr_arg(args, 2, 0)?;
                ex(self.point3d_translate(p, [&x, &y, &z])?)
            }
            _ => return Ok(None),
        }))
    }
    fn geom_linear_method(
        &self,
        name: &str,
        l: &Expr,
        g: GeomClass,
        args: &[GArg],
    ) -> Result<Option<GVal>> {
        let a0 = arg(args, 0);
        Ok(Some(match name {
            "direction" => ex(self.linear_direction(l)?),
            "angle_between" | "smallest_angle_between" => {
                let o = self.entity_arg(args, 0)?;
                ex(self.linear_angle_between(l, &o, name == "smallest_angle_between")?)
            }
            "contains" => {
                let (b, sympy_bool) = self.linear_contains_sym(l, &a0)?;
                if sympy_bool {
                    ex(self.boolean(b))
                } else {
                    GVal::Bool(b)
                }
            }
            "is_parallel" => GVal::Bool(self.linear_is_parallel(l, &self.entity_arg(args, 0)?)?),
            "is_perpendicular" => self
                .linear_is_perpendicular(l, &self.entity_arg(args, 0)?)?
                .into(),
            "parallel_line" => ex(self.linear_parallel_line(l, &a0)?),
            "perpendicular_line" => ex(self.linear_perpendicular_line(l, &a0)?),
            "perpendicular_segment" => ex(self.linear_perpendicular_segment(l, &a0)?),
            "projection" => ex(self.linear_projection(l, &a0)?),
            "bisectors" => GVal::list(self.linear_bisectors(l, &self.entity_arg(args, 0)?)?),
            "equals" => GVal::Bool(self.linear_equals(l, &a0)?),
            "_span_test" => GVal::Int(self.span_test(l, &self.entity_arg(args, 0)?)?),
            "midpoint" if g.is_segment() => ex(self.segment_midpoint(l)?),
            "perpendicular_bisector" if g.is_segment() => {
                ex(self.segment_perpendicular_bisector(l, &a0)?)
            }
            "slope" if g.is_a("LinearEntity2D") => ex(self.linear_slope(l)?),
            "coefficients" if g == G::Line2D => GVal::tuple(self.line_coefficients(l)?),
            "equation" if g == G::Line2D => ex(self.line_equation(l, &a0, &arg(args, 1))?),
            "equation" if g == G::Line3D => {
                ex(self.line3d_equation(l, [&a0, &arg(args, 1), &arg(args, 2), &arg(args, 3)])?)
            }
            "xdirection" if g.is_ray() => ex(self.ray_direction_sign(l, 0)?),
            "ydirection" if g.is_ray() => ex(self.ray_direction_sign(l, 1)?),
            "zdirection" if g == G::Ray3D => ex(self.ray_direction_sign(l, 2)?),
            "closing_angle" => ex(self.ray_closing_angle(l, &self.entity_arg(args, 0)?)?),
            "direction_ratio" if g.is_a("LinearEntity3D") => {
                GVal::list(self.linear_direction_ratio(l)?)
            }
            "direction_cosine" if g.is_a("LinearEntity3D") => {
                GVal::list(self.linear_direction_cosine(l)?)
            }
            _ => return Ok(None),
        }))
    }
    fn geom_ellipse_method(&self, name: &str, e: &Expr, args: &[GArg]) -> Result<Option<GVal>> {
        let a0 = arg(args, 0);
        Ok(Some(match name {
            "apoapsis" => ex(self.ellipse_apsis(e, 1)?),
            "periapsis" => ex(self.ellipse_apsis(e, -1)?),
            "area" => ex(self.ellipse_area(e)?),
            "circumference" => ex(self.ellipse_circumference(e)?),
            "eccentricity" => ex(self.ellipse_eccentricity(e)?),
            "equation" => ex(self.ellipse_equation(e, &a0, &arg(args, 1), &arg(args, 2))?),
            "evolute" => ex(self.ellipse_evolute(e, &a0, &arg(args, 1))?),
            "foci" => GVal::tuple(self.ellipse_foci(e)?),
            "focus_distance" => ex(self.ellipse_focus_distance(e)?),
            "hradius" => ex(self.ellipse_hradius(e)),
            "vradius" => ex(self.ellipse_vradius(e)?),
            "major" => ex(self.ellipse_major_minor(e, false)?),
            "minor" => ex(self.ellipse_major_minor(e, true)?),
            "is_tangent" => {
                let o = self.entity_arg(args, 0)?;
                GVal::Bool(self.ellipse_is_tangent(e, &o)?)
            }
            "normal_lines" => {
                let prec = match arg(args, 1) {
                    GArg::Expr(n) => n.as_number().map(|n| n.to_f64() as i64),
                    _ => None,
                };
                GVal::list(self.ellipse_normal_lines(e, &a0, prec)?)
            }
            "semilatus_rectum" => ex(self.ellipse_semilatus_rectum(e)?),
            "auxiliary_circle" => ex(self.ellipse_auxiliary_circle(e)?),
            "director_circle" => ex(self.ellipse_director_circle(e)?),
            "tangent_lines" => GVal::list(self.ellipse_tangent_lines(e, &a0)?),
            "second_moment_of_area" => {
                let p = if a0.is_none() {
                    None
                } else {
                    Some(self.to_point(&a0, None)?)
                };
                let v = self.ellipse_second_moment_of_area(e, p.as_ref())?;
                if p.is_none() {
                    // `I_xy = 0`, a Python int.
                    GVal::Tuple(vec![ex(v[0].clone()), ex(v[1].clone()), GVal::Int(0)])
                } else {
                    GVal::tuple(v)
                }
            }
            "polar_second_moment_of_area" => {
                let s = self.ellipse_second_moment_of_area(e, None)?;
                ex(self.add([s[0].clone(), s[1].clone()])?)
            }
            "section_modulus" => GVal::tuple(self.ellipse_section_modulus(e, &a0)?),
            _ => return Ok(None),
        }))
    }
    fn geom_polygon_method(
        &self,
        name: &str,
        p: &Expr,
        g: GeomClass,
        args: &[GArg],
    ) -> Result<Option<GVal>> {
        let a0 = arg(args, 0);
        let regular = g == G::RegularPolygon;
        let tri = g == G::Triangle;
        Ok(Some(match name {
            "area" => ex(self.polygon_area(p)?),
            "angles" => dict(self.polygon_angles(p)?),
            "perimeter" => ex(self.polygon_perimeter(p)?),
            "vertices" if tri => GVal::tuple(p.args().to_vec()),
            "vertices" => GVal::list(self.polygon_vertices(p)?),
            "centroid" => ex(self.polygon_centroid(p)?),
            "second_moment_of_area" => {
                let q = if a0.is_none() {
                    None
                } else {
                    Some(self.to_point(&a0, None)?)
                };
                GVal::tuple(self.polygon_second_moment_of_area(p, q.as_ref())?)
            }
            "first_moment_of_area" => GVal::tuple(self.polygon_first_moment_of_area(p, &a0)?),
            "polar_second_moment_of_area" => {
                let s = self.polygon_second_moment_of_area(p, None)?;
                ex(self.add([s[0].clone(), s[1].clone()])?)
            }
            "section_modulus" => GVal::tuple(self.polygon_section_modulus(p, &a0)?),
            "sides" => GVal::list(self.polygon_sides(p)?),
            "is_convex" => GVal::Bool(self.polygon_is_convex(p)?),
            "cut_section" => {
                let line = self.entity_arg(args, 0)?;
                let (a, b) = self.polygon_cut_section(p, &line)?;
                GVal::Tuple(vec![a.map_or(GVal::None, ex), b.map_or(GVal::None, ex)])
            }
            "bisectors" if tri => dict(self.triangle_bisectors(p)?),
            "bisectors" => {
                let prec = match a0 {
                    GArg::Expr(n) => n.as_number().map(|n| n.to_f64() as i64),
                    _ => None,
                };
                dict(self.polygon_bisectors(p, prec)?)
            }
            "_do_poly_distance" => {
                let o = self.entity_arg(args, 0)?;
                ex(self.do_poly_distance(p, &o)?)
            }
            // RegularPolygon
            "spin" if regular => {
                // `self._rot += angle`: not renormalized.
                let mut a = p.args().to_vec();
                // This is Python's augmented scalar addition, not an explicit
                // sympify call. Preserve its operand diagnostic on failure.
                let operand_error = || {
                    type_error(format!(
                        "unsupported operand type(s) for +=: '{}' and '{}'",
                        crate::order::class_name(&a[3]),
                        a0.type_name()
                    ))
                };
                let angle = self.sympify_arg(&a0).map_err(|error| match error {
                    Error::Type(_) => operand_error(),
                    other => other,
                })?;
                a[3] = self
                    .add([a[3].clone(), angle])
                    .map_err(|error| match error {
                        Error::Type(_) => operand_error(),
                        other => other,
                    })?;
                ex(self.geom(G::RegularPolygon, a))
            }
            "center" | "circumcenter" if regular => ex(p.args()[0].clone()),
            "radius" | "circumradius" if regular => ex(p.args()[1].clone()),
            "rotation" if regular => ex(p.args()[3].clone()),
            "apothem" | "inradius" if regular => ex(self.regular_apothem(p)?),
            "interior_angle" if regular => ex(self.regular_interior_angle(p)?),
            "exterior_angle" if regular => ex(self.regular_exterior_angle(p)?),
            "circumcircle" if regular => ex(self.regular_circumcircle(p)?),
            "incircle" if regular => ex(self.regular_incircle(p)?),
            // Triangle
            "is_equilateral" if tri => GVal::Bool(self.triangle_is_equilateral(p)?),
            "is_isosceles" if tri => GVal::Bool(self.triangle_is_isosceles(p)?),
            "is_scalene" if tri => GVal::Bool(self.triangle_is_scalene(p)?),
            "is_right" if tri => GVal::Bool(self.triangle_is_right(p)?),
            "altitudes" if tri => dict(self.triangle_altitudes(p)?),
            "orthocenter" if tri => ex(self.triangle_orthocenter(p)?),
            "circumcenter" if tri => ex(self.triangle_circumcenter(p)?),
            "circumradius" if tri => ex(self.triangle_circumradius(p)?),
            "circumcircle" if tri => ex(self.triangle_circumcircle(p)?),
            "incenter" if tri => ex(self.triangle_incenter(p)?),
            "inradius" if tri => ex(self.triangle_inradius(p)?),
            "incircle" if tri => ex(self.triangle_incircle(p)?),
            "exradii" if tri => dict(self.triangle_exradii(p)?),
            "excenters" if tri => dict(self.triangle_excenters(p)?),
            "medians" if tri => dict(self.triangle_medians(p)?),
            "medial" if tri => ex(self.triangle_medial(p)?),
            "nine_point_circle" if tri => ex(self.triangle_nine_point_circle(p)?),
            "eulerline" if tri => ex(self.triangle_eulerline(p)?),
            _ => return Ok(None),
        }))
    }
    fn geom_other_method(
        &self,
        name: &str,
        e: &Expr,
        g: GeomClass,
        args: &[GArg],
        kw: &Kw,
    ) -> Result<Option<GVal>> {
        let a0 = arg(args, 0);
        Ok(Some(match (g, name) {
            (G::Curve, "free_symbols") => {
                GVal::Set(self.curve_free_symbols(e).into_iter().map(ex).collect())
            }
            (G::Curve, "rotate") => {
                let angle = self.expr_arg(args, 0, 0)?;
                ex(self.curve_rotate(e, &angle, &arg(args, 1))?)
            }
            (G::Parabola, "axis_of_symmetry") => ex(self.parabola_axis_of_symmetry(e)?),
            (G::Parabola, "equation") => ex(self.parabola_equation(e, &a0, &arg(args, 1))?),
            (G::Parabola, "focal_length") => ex(self.parabola_focal_length(e)?),
            (G::Parabola, "p_parameter") => ex(self.parabola_p_parameter(e)?),
            (G::Parabola, "vertex") => ex(self.parabola_vertex(e)?),
            (G::Plane, "angle_between") => {
                let o = self.entity_arg(args, 0)?;
                self.plane_angle_between(e, &o)?.map_or(GVal::None, ex)
            }
            (G::Plane, "arbitrary_point") => {
                ex(self.plane_arbitrary_point(e, &a0, &arg(args, 1))?)
            }
            (G::Plane, "equals") => GVal::Bool(self.plane_equals(e, &a0)?),
            (G::Plane, "equation") => {
                ex(self.plane_equation(e, &a0, &arg(args, 1), &arg(args, 2))?)
            }
            (G::Plane, "is_coplanar") => {
                let o = self.entity_arg(args, 0)?;
                self.plane_is_coplanar(e, &o)?.into()
            }
            (G::Plane, "is_parallel") => {
                let o = self.entity_arg(args, 0)?;
                self.plane_is_parallel(e, &o)?.into()
            }
            (G::Plane, "is_perpendicular") => {
                let o = self.entity_arg(args, 0)?;
                GVal::Bool(self.plane_is_perpendicular(e, &o)?)
            }
            (G::Plane, "parallel_plane") => ex(self.plane_parallel_plane(e, &a0)?),
            (G::Plane, "perpendicular_line") => ex(self.plane_perpendicular_line(e, &a0)?),
            (G::Plane, "perpendicular_plane") => ex(self.plane_perpendicular_plane(e, args)?),
            (G::Plane, "projection_line") => {
                let o = match &a0 {
                    GArg::Expr(o) => o.clone(),
                    _ => return Err(not_implemented("Enter a linear entity only")),
                };
                ex(self.plane_projection_line(e, &o)?)
            }
            (G::Plane, "projection") => ex(self.plane_projection(e, &a0)?),
            (G::Plane, "parameter_value") => self.plane_parameter_value(
                e,
                &a0,
                &arg(args, 1),
                &kwarg_or_none(kw, "v").or(&arg(args, 2)),
            )?,
            _ => return Ok(None),
        }))
    }
}
