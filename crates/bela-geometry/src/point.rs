//! `Point`, `Point2D` and `Point3D` (`sympy/geometry/point.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{
    GArg, GeomClass, class, geometry_error, is_geom, is_point, py_truthy, type_error, undecidable,
    value_error, warn,
};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::matrix_data::Matrix;

pub mod arithmetic;
pub mod metrics;
pub mod relations;
pub mod transforms;
pub mod vectors;

pub(crate) fn global_evaluate() -> bool {
    crate::parameters::evaluate()
}

/// `on_morph`: what a change of dimension does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnMorph {
    Ignore,
    Warn,
    Error,
    Invalid,
}

impl OnMorph {
    pub fn from_name(s: &str) -> OnMorph {
        match s {
            "ignore" => OnMorph::Ignore,
            "warn" => OnMorph::Warn,
            "error" => OnMorph::Error,
            _ => OnMorph::Invalid,
        }
    }
}

/// The keywords of `Point(...)`.
#[derive(Clone, Debug)]
pub struct PointKw {
    /// `None`: `global_parameters.evaluate`.
    pub evaluate: Option<bool>,
    pub dim: Option<usize>,
    pub on_morph: OnMorph,
}

impl Default for PointKw {
    fn default() -> Self {
        PointKw {
            evaluate: None,
            dim: None,
            on_morph: OnMorph::Ignore,
        }
    }
}

impl PointKw {
    pub fn dim(dim: usize) -> PointKw {
        PointKw {
            dim: Some(dim),
            ..PointKw::default()
        }
    }

    pub fn noeval() -> PointKw {
        PointKw {
            evaluate: Some(false),
            ..PointKw::default()
        }
    }
}

/// The coordinates of a point.
pub(crate) fn coords(p: &Expr) -> &[Expr] {
    p.args()
}

/// `str(x)` of an argument, for messages.
pub(crate) fn arg_str(a: &GArg) -> String {
    match a {
        GArg::None => "None".into(),
        GArg::Bool(b) => if *b { "True" } else { "False" }.into(),
        GArg::Expr(e) => crate::display::to_str(e),
        GArg::Seq(v) | GArg::List(v) => {
            let items: Vec<String> = v.iter().map(arg_str).collect();
            if items.len() == 1 {
                format!("({},)", items[0])
            } else {
                format!("({})", items.join(", "))
            }
        }
        GArg::Str(s) => s.clone(),
        GArg::Mapping(_) => "<dict object>".into(),
        GArg::Matrix(_) => "Matrix".into(),
        GArg::Other(n) => format!("<{n} object>"),
    }
}

/// Whether the argument is a sequence (`is_sequence`).
pub(crate) fn seq_items(a: &GArg) -> Option<Vec<GArg>> {
    match a {
        GArg::Seq(v) | GArg::List(v) => Some(v.clone()),
        GArg::Expr(e) if is_point(e) || matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(GArg::Expr).collect())
        }
        _ => None,
    }
}

/// `isinstance(e, Expr)`.
fn is_expr(e: &Expr) -> bool {
    crate::build::logic::is_expr(e) && !is_geom(e)
}

/// The geometry evaluate-or-not Point class for `n` coordinates.
fn point_class(n: usize) -> GeomClass {
    match n {
        2 => GeomClass::Point2D,
        3 => GeomClass::Point3D,
        _ => GeomClass::Point,
    }
}

/// A `ZeroTest`-like policy: `abs(x.n(2)) < 1e-12 if x.is_number else
/// x.is_zero`, as `Point.affine_rank` passes to `rank`.
struct NearZero<'a> {
    c: &'a Context,
}

impl bela_matrix::EliminationPolicy for NearZero<'_> {
    type Value = Option<bool>;
    type Error = crate::matrix_data::MatrixError;
    fn test(&mut self, x: &Expr) -> Result<Self::Value, Self::Error> {
        if crate::assume::is_number(x) {
            let n = self
                .c
                .evalf(x, 2, &Default::default())
                .map_err(|e| Error::Unsupported(format!("{e:?}")))?;
            let a = self.c.gabs(&n)?;
            let lim = self.c.float(1e-12);
            return Ok(super::fuzzy(&self.c.glt(&a, &lim)?));
        }
        Ok(crate::assume::facts(x).zero())
    }
    fn truth(&self, v: &Self::Value) -> Result<bool, Self::Error> {
        Ok(*v == Some(true))
    }
    fn eq(&self, v: &Self::Value, b: bool) -> Result<bool, Self::Error> {
        Ok(*v == Some(b))
    }
    fn unknown(&self, v: &Self::Value) -> bool {
        v.is_none()
    }
    fn false_identity(&self, v: &Self::Value) -> bool {
        *v == Some(false)
    }
    fn simplify(&mut self, x: &Expr) -> Result<Expr, Self::Error> {
        self.c.matrix_pivot_simplify(x)
    }
}

fn not_implemented_dim() -> Error {
    super::not_implemented("ambient_dimension")
}

/// `list(uniq(points))`: without repeats, in order.
pub(crate) fn uniq(v: Vec<Expr>) -> Vec<Expr> {
    let mut out: Vec<Expr> = Vec::with_capacity(v.len());
    for p in v {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// `set(pairs)` in order of first appearance.
pub(crate) fn uniq_pairs(v: Vec<(Expr, Expr)>) -> Vec<(Expr, Expr)> {
    let mut out: Vec<(Expr, Expr)> = Vec::with_capacity(v.len());
    for p in v {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PointContext {
    /// `Point(*args, **kwargs)`.
    fn gpoint_new(&self, args: &[GArg], kw: &PointKw) -> Result<Expr>;
    /// `Point._normalize_dimension(*points, dim=dim, on_morph=on_morph)`
    /// (the points already `Point`s). `dim` is the class's
    /// `_ambient_dimension` or the keyword.
    fn normalize_dimension(
        &self,
        points: &[Expr],
        dim: Option<usize>,
        on_morph: Option<OnMorph>,
    ) -> Result<Vec<Expr>>;
    /// `e.ambient_dimension`.
    fn ambient_dimension(&self, e: &Expr) -> Result<usize>;
}

impl PointContext for crate::Context {
    fn gpoint_new(&self, args: &[GArg], kw: &PointKw) -> Result<Expr> {
        let mut evaluate = kw.evaluate.unwrap_or_else(global_evaluate);
        let coords_arg = if args.len() == 1 {
            args[0].clone()
        } else {
            GArg::Seq(args.to_vec())
        };
        if let GArg::Expr(p) = &coords_arg
            && is_point(p)
        {
            evaluate = false;
            if kw.dim.is_none_or(|d| d == p.args().len()) {
                return Ok(p.clone());
            }
        }
        let Some(mut items) = seq_items(&coords_arg) else {
            return Err(type_error(format!(
                "\nExpecting sequence of coordinates, not `{}`",
                coords_arg.type_name()
            )));
        };
        if items.is_empty()
            && let Some(d) = kw.dim
            && d > 0
        {
            items = vec![GArg::Expr(self.zero()); d];
        }
        let coords = items
            .iter()
            .map(|a| self.sympify_arg(a))
            .collect::<Result<Vec<_>>>()?;
        let dim = kw.dim.unwrap_or(coords.len());
        if coords.len() < 2 {
            return Err(value_error(
                "\nPoint requires 2 or more coordinates or keyword `dim` > 1.",
            ));
        }
        if coords.len() != dim {
            let tuple = self.tuple(&coords)?;
            let message = format!(
                "Dimension of {} needs to be changed from {} to {}.",
                crate::display::to_str(&tuple),
                coords.len(),
                dim
            );
            match kw.on_morph {
                OnMorph::Ignore => {}
                OnMorph::Error => return Err(value_error(message)),
                OnMorph::Warn => warn(message),
                OnMorph::Invalid => {
                    return Err(value_error(
                        "\non_morph value should be 'error', 'warn' or 'ignore'.",
                    ));
                }
            }
        }
        if coords.iter().skip(dim).any(py_truthy) {
            return Err(value_error("Nonzero coordinates cannot be removed."));
        }
        for a in &coords {
            if crate::assume::is_number(a) && is_expr(a) {
                let im = self.func(Func::Im, std::slice::from_ref(a))?;
                if crate::assume::facts(&im).zero() == Some(false) {
                    return Err(value_error("Imaginary coordinates are not permitted."));
                }
            }
        }
        if !coords.iter().all(is_expr) {
            return Err(type_error("Coordinates must be valid SymPy expressions."));
        }
        let mut coords: Vec<Expr> = coords.into_iter().take(dim).collect();
        coords.resize(dim, self.zero());
        if evaluate {
            coords = self.rationalize_floats(&coords)?;
        }
        Ok(self.geom(point_class(coords.len()), coords))
    }
    fn normalize_dimension(
        &self,
        points: &[Expr],
        dim: Option<usize>,
        on_morph: Option<OnMorph>,
    ) -> Result<Vec<Expr>> {
        let dims: Vec<usize> = points
            .iter()
            .map(|p| self.ambient_dimension(p))
            .collect::<Result<_>>()?;
        let dim = match dim {
            Some(d) => d,
            None => match dims.iter().max() {
                Some(&d) => d,
                None => return Ok(vec![]),
            },
        };
        if dims.iter().all(|&d| d == dim) {
            return Ok(points.to_vec());
        }
        let kw = PointKw {
            evaluate: None,
            dim: Some(dim),
            on_morph: on_morph.unwrap_or(OnMorph::Warn),
        };
        points
            .iter()
            .map(|p| self.gpoint_new(&[GArg::Expr(p.clone())], &kw))
            .collect()
    }
    fn ambient_dimension(&self, e: &Expr) -> Result<usize> {
        let Some(g) = class(e) else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'ambient_dimension'",
                crate::order::class_name(e)
            )));
        };
        Ok(match g {
            GeomClass::Point | GeomClass::Point2D | GeomClass::Point3D => e.args().len(),
            g if g.is_linear() => e.args()[0].args().len(),
            GeomClass::Ellipse | GeomClass::Circle | GeomClass::Parabola => 2,
            GeomClass::Polygon | GeomClass::Triangle => e.args()[0].args().len(),
            GeomClass::RegularPolygon => 2,
            GeomClass::Curve => e.args()[0].args().len(),
            GeomClass::Plane => 3,
            _ => {
                return Err(not_implemented_dim());
            }
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PointContextInternal {
    /// `xs.xreplace({f: simplify(nsimplify(f, rational=True)) for f in
    /// xs.atoms(Float)})`.
    fn rationalize_floats(&self, xs: &[Expr]) -> Result<Vec<Expr>>;
    /// `Point(coords)` (evaluating as `global_parameters.evaluate` says).
    fn pt(&self, coords: Vec<Expr>) -> Result<Expr>;
    /// `Point(coords, evaluate=False)`.
    fn pt_raw(&self, coords: Vec<Expr>) -> Result<Expr>;
    /// `Point(x, y)` of two integers.
    fn pt_ints(&self, xs: &[i64]) -> Result<Expr>;
    /// `Point(a, dim=dim)`.
    fn to_point(&self, a: &GArg, dim: Option<usize>) -> Result<Expr>;
    /// `Point(e, dim=dim)` of an expression.
    fn as_point(&self, e: &Expr, dim: Option<usize>) -> Result<Expr>;
    /// `_normalize_dimension` of two points.
    fn normalize2(&self, a: &Expr, b: &Expr) -> Result<(Expr, Expr)>;
    /// `p._eval_evalf(prec)`, with `dps` digits.
    fn point_evalf(&self, p: &Expr, dps: i64) -> Result<Expr>;
    /// `x.evalf(n=dps)`.
    fn gevalf(&self, x: &Expr, dps: i64) -> Result<Expr>;
    /// `Point3D(x, y, z)`.
    fn pt3(&self, v: Vec<Expr>) -> Result<Expr>;
}

impl PointContextInternal for crate::Context {
    fn rationalize_floats(&self, xs: &[Expr]) -> Result<Vec<Expr>> {
        let floats = crate::traverse::post_order(xs)
            .into_iter()
            .filter(|e| matches!(e.node(), Node::Number(crate::Number::Float(_))))
            .collect::<Vec<_>>();
        if floats.is_empty() {
            return Ok(xs.to_vec());
        }
        let mut map = crate::hash::ExprMap::default();
        for f in floats {
            let opts = crate::build::simplification_options::NsimplifyOpts {
                rational: Some(true),
                ..Default::default()
            };
            let r = self.nsimplify(&f, &opts)?;
            map.insert(f, self.gsimp(&r)?);
        }
        crate::subs::xreplace(xs, &map)
    }
    fn pt(&self, coords: Vec<Expr>) -> Result<Expr> {
        self.gpoint_new(
            &[GArg::Seq(coords.into_iter().map(GArg::Expr).collect())],
            &PointKw::default(),
        )
    }
    fn pt_raw(&self, coords: Vec<Expr>) -> Result<Expr> {
        self.gpoint_new(
            &[GArg::Seq(coords.into_iter().map(GArg::Expr).collect())],
            &PointKw::noeval(),
        )
    }
    fn pt_ints(&self, xs: &[i64]) -> Result<Expr> {
        self.pt(xs.iter().map(|&x| self.integer(x)).collect())
    }
    fn to_point(&self, a: &GArg, dim: Option<usize>) -> Result<Expr> {
        self.gpoint_new(
            std::slice::from_ref(a),
            &PointKw {
                dim,
                ..PointKw::default()
            },
        )
    }
    fn as_point(&self, e: &Expr, dim: Option<usize>) -> Result<Expr> {
        self.to_point(&GArg::Expr(e.clone()), dim)
    }
    fn normalize2(&self, a: &Expr, b: &Expr) -> Result<(Expr, Expr)> {
        let v = self.normalize_dimension(&[a.clone(), b.clone()], None, None)?;
        Ok((v[0].clone(), v[1].clone()))
    }
    fn point_evalf(&self, p: &Expr, dps: i64) -> Result<Expr> {
        let v = coords(p)
            .iter()
            .map(|x| self.gevalf(x, dps))
            .collect::<Result<Vec<_>>>()?;
        self.pt_raw(v)
    }
    fn gevalf(&self, x: &Expr, dps: i64) -> Result<Expr> {
        self.evalf(x, dps, &Default::default())
            .map_err(|e| Error::Unsupported(format!("evalf: {e:?}")))
    }
    fn pt3(&self, v: Vec<Expr>) -> Result<Expr> {
        self.gpoint_new(
            &[GArg::Seq(v.into_iter().map(GArg::Expr).collect())],
            &PointKw::dim(3),
        )
    }
}
