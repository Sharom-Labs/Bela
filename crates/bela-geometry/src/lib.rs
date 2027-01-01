//! `sympy.geometry`: points, lines, rays and segments, ellipses and
//! circles, polygons, curves, parabolas and planes.
//!
//! Every entity is a `Compound::Ext` node of family `GEOM` (see
//! [`GeomClass::head`]) whose arguments are
//! SymPy's (`Point2D(x, y)`, `Segment2D(p1, p2)`, `Circle(center, r)`,
//! ...). The constructors evaluate as SymPy's `__new__` do, and the
//! methods are ported here, formula for formula, so their results print as
//! SymPy's:
//!
//! - this module: the classes, the values crossing the Python boundary
//!   ([`GArg`], [`GVal`]), errors and warnings, small helpers;
//! - [`point`]: `Point`, `Point2D`, `Point3D`;
//! - [`linear`]: the lines, rays and segments in 2-D, 3-D and n-D;
//! - [`ellipse`]: `Ellipse` and `Circle`;
//! - [`polygon`]: `Polygon`, `RegularPolygon` and `Triangle`;
//! - [`curve`], [`parabola`], [`plane`];
//! - [`entity`]: what all entities share (transformations, `encloses`,
//!   `parameter_value`, ...);
//! - [`util`]: `intersection`, `convex_hull`, `centroid`, `idiff`, ...;
//! - [`call`]: the methods by name, for the bindings;
//! - [`intpoly`]: `sympy.integrals.intpoly`, integration over polytopes;
//! - [`regions`]: `parametric_region_list` of the entities
//!   (`sympy.vector`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod call;
pub mod curve;
pub mod ellipse;
pub mod entity;
mod family;
mod install;
pub mod intpoly;
pub mod linear;
#[cfg(test)]
mod master_tests;
pub mod parabola;
pub mod plane;
pub mod point;
pub mod polygon;
mod print;
pub mod regions;
pub mod sets;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
pub mod util;

use std::cell::RefCell;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::matrix_data::Matrix;

pub use install::install;

macro_rules! classes {
    ($($(#[$doc:meta])* $v:ident),* $(,)?) => {
        /// The classes of `sympy.geometry` (instantiable ones).
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum GeomClass {
            $($(#[$doc])* $v,)*
        }

        impl GeomClass {
            pub const ALL: &'static [GeomClass] = &[$(GeomClass::$v,)*];

            /// The SymPy class name.
            pub fn name(self) -> &'static str {
                match self {
                    $(GeomClass::$v => stringify!($v),)*
                }
            }

            pub fn from_name(name: &str) -> Option<GeomClass> {
                match name {
                    $(stringify!($v) => Some(GeomClass::$v),)*
                    _ => None,
                }
            }
        }
    };
}

classes! {
    /// `GeometryEntity(*args)`, the base class instantiated directly.
    GeometryEntity,
    /// `Point(*coords)` of a dimension other than 2 and 3.
    Point,
    Point2D,
    Point3D,
    /// `Line(p1, p2)` of a dimension other than 2 and 3.
    Line,
    Ray,
    Segment,
    Line2D,
    Ray2D,
    Segment2D,
    Line3D,
    Ray3D,
    Segment3D,
    /// `LinearEntity(p1, p2)`, the base class instantiated directly.
    LinearEntity,
    LinearEntity2D,
    LinearEntity3D,
    /// `Ellipse(center, hradius, vradius)`.
    Ellipse,
    /// `Circle(center, radius)`.
    Circle,
    /// `Polygon(*vertices)`, more than three.
    Polygon,
    /// `RegularPolygon(center, radius, n, rot)`, `rot` normalized.
    RegularPolygon,
    Triangle,
    /// `Curve(Tuple(fx, fy), Tuple(t, a, b))`.
    Curve,
    /// `Parabola(focus, directrix)`.
    Parabola,
    /// `Plane(p1, Tuple(*normal_vector))`.
    Plane,
}

use GeomClass as G;

impl GeomClass {
    /// SymPy's class hierarchy: whether `self` is a subclass of the class
    /// named `base` (`"LinearEntity"`, `"GeometrySet"`, ...).
    pub fn is_a(self, base: &str) -> bool {
        self.mro().contains(&base)
    }

    /// The names of the classes of `sympy.geometry` in the MRO.
    pub fn mro(self) -> &'static [&'static str] {
        match self {
            G::GeometryEntity => &["GeometryEntity"],
            G::Point => &["Point", "GeometryEntity"],
            G::Point2D => &["Point2D", "Point", "GeometryEntity"],
            G::Point3D => &["Point3D", "Point", "GeometryEntity"],
            G::LinearEntity => &["LinearEntity", "GeometrySet", "GeometryEntity"],
            G::LinearEntity2D => &[
                "LinearEntity2D",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::LinearEntity3D => &[
                "LinearEntity3D",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::Line => &["Line", "LinearEntity", "GeometrySet", "GeometryEntity"],
            G::Ray => &["Ray", "LinearEntity", "GeometrySet", "GeometryEntity"],
            G::Segment => &["Segment", "LinearEntity", "GeometrySet", "GeometryEntity"],
            G::Line2D => &[
                "Line2D",
                "LinearEntity2D",
                "Line",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::Ray2D => &[
                "Ray2D",
                "LinearEntity2D",
                "Ray",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::Segment2D => &[
                "Segment2D",
                "LinearEntity2D",
                "Segment",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::Line3D => &[
                "Line3D",
                "LinearEntity3D",
                "Line",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::Ray3D => &[
                "Ray3D",
                "LinearEntity3D",
                "Ray",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::Segment3D => &[
                "Segment3D",
                "LinearEntity3D",
                "Segment",
                "LinearEntity",
                "GeometrySet",
                "GeometryEntity",
            ],
            G::Ellipse => &["Ellipse", "GeometrySet", "GeometryEntity"],
            G::Circle => &["Circle", "Ellipse", "GeometrySet", "GeometryEntity"],
            G::Polygon => &["Polygon", "GeometrySet", "GeometryEntity"],
            G::RegularPolygon => &["RegularPolygon", "Polygon", "GeometrySet", "GeometryEntity"],
            G::Triangle => &["Triangle", "Polygon", "GeometrySet", "GeometryEntity"],
            G::Curve => &["Curve", "GeometrySet", "GeometryEntity"],
            G::Parabola => &["Parabola", "GeometrySet", "GeometryEntity"],
            G::Plane => &["Plane", "GeometryEntity"],
        }
    }

    /// The SymPy module defining the class.
    pub fn module(self) -> &'static str {
        match self {
            G::GeometryEntity => "sympy.geometry.entity",
            G::Point | G::Point2D | G::Point3D => "sympy.geometry.point",
            G::Ellipse | G::Circle => "sympy.geometry.ellipse",
            G::Polygon | G::RegularPolygon | G::Triangle => "sympy.geometry.polygon",
            G::Curve => "sympy.geometry.curve",
            G::Parabola => "sympy.geometry.parabola",
            G::Plane => "sympy.geometry.plane",
            _ => "sympy.geometry.line",
        }
    }

    /// Whether this is a `GeometrySet` (also a SymPy `Set`).
    pub fn is_set(self) -> bool {
        self.is_a("GeometrySet")
    }

    pub fn is_point(self) -> bool {
        matches!(self, G::Point | G::Point2D | G::Point3D)
    }

    pub fn is_linear(self) -> bool {
        self.is_a("LinearEntity")
    }

    pub fn is_line(self) -> bool {
        matches!(self, G::Line | G::Line2D | G::Line3D)
    }

    pub fn is_ray(self) -> bool {
        matches!(self, G::Ray | G::Ray2D | G::Ray3D)
    }

    pub fn is_segment(self) -> bool {
        matches!(self, G::Segment | G::Segment2D | G::Segment3D)
    }

    pub fn is_ellipse(self) -> bool {
        matches!(self, G::Ellipse | G::Circle)
    }

    pub fn is_polygon(self) -> bool {
        matches!(self, G::Polygon | G::RegularPolygon | G::Triangle)
    }

    /// The index in `entity.ordering_of_classes` of the first class of
    /// the MRO listed there.
    pub fn ordering_index(self) -> Option<usize> {
        const ORDER: &[&str] = &[
            "Point2D",
            "Point3D",
            "Point",
            "Segment2D",
            "Ray2D",
            "Line2D",
            "Segment3D",
            "Line3D",
            "Ray3D",
            "Segment",
            "Ray",
            "Line",
            "Plane",
            "Triangle",
            "RegularPolygon",
            "Polygon",
            "Circle",
            "Ellipse",
            "Curve",
            "Parabola",
        ];
        self.mro()
            .iter()
            .find_map(|n| ORDER.iter().position(|o| o == n))
    }
}

/// The geometry class of `e`, if it is a geometric entity.
pub fn class(e: &Expr) -> Option<GeomClass> {
    match e.node() {
        Node::Compound(k, _) => GeomClass::of(*k),
        _ => None,
    }
}

/// Whether `e` is a geometric entity.
pub fn is_geom(e: &Expr) -> bool {
    class(e).is_some()
}

/// Whether `e` is a `Point` (of any dimension).
pub fn is_point(e: &Expr) -> bool {
    class(e).is_some_and(GeomClass::is_point)
}

pub fn is_a(e: &Expr, base: &str) -> bool {
    class(e).is_some_and(|g| g.is_a(base))
}

fn is_linear(e: &Expr) -> bool {
    class(e).is_some_and(GeomClass::is_linear)
}

// -- values crossing the Python boundary ------------------------------------

/// An argument from Python: a SymPy object, a Python sequence (a tuple or
/// list, elements converted), a string, `None`, a bool, a matrix, or
/// something else (its type name).
#[derive(Clone, Debug)]
pub enum GArg {
    None,
    Bool(bool),
    Expr(Expr),
    Seq(Vec<GArg>),
    List(Vec<GArg>),
    Mapping(Vec<(GArg, GArg)>),
    Str(String),
    Matrix(Matrix),
    Other(String),
}

impl GArg {
    pub fn is_none(&self) -> bool {
        matches!(self, GArg::None)
    }

    pub fn expr(&self) -> Option<&Expr> {
        match self {
            GArg::Expr(e) => Some(e),
            _ => None,
        }
    }

    /// Python's truth value of the argument (`if pt:`).
    pub fn truthy(&self) -> bool {
        match self {
            GArg::None => false,
            GArg::Bool(b) => *b,
            GArg::Expr(e) => py_truthy(e),
            GArg::Seq(v) | GArg::List(v) => !v.is_empty(),
            GArg::Mapping(v) => !v.is_empty(),
            GArg::Str(s) => !s.is_empty(),
            GArg::Matrix(_) | GArg::Other(_) => true,
        }
    }

    /// `func_name(arg)`.
    pub fn type_name(&self) -> String {
        match self {
            GArg::None => "NoneType".into(),
            GArg::Bool(_) => "bool".into(),
            GArg::Expr(e) => crate::order::class_name(e).into(),
            GArg::Seq(_) => "tuple".into(),
            GArg::List(_) => "list".into(),
            GArg::Mapping(_) => "dict".into(),
            GArg::Str(_) => "str".into(),
            GArg::Matrix(_) => "MutableDenseMatrix".into(),
            GArg::Other(n) => n.clone(),
        }
    }
}

/// A result for Python.
#[derive(Clone, Debug)]
pub enum GVal {
    None,
    Bool(bool),
    Int(i64),
    Str(String),
    Expr(Expr),
    List(Vec<GVal>),
    Tuple(Vec<GVal>),
    Dict(Vec<(GVal, GVal)>),
    Set(Vec<GVal>),
    /// A mutable `Matrix`.
    Matrix(Matrix),
}

impl From<Expr> for GVal {
    fn from(e: Expr) -> GVal {
        GVal::Expr(e)
    }
}

impl From<bool> for GVal {
    fn from(b: bool) -> GVal {
        GVal::Bool(b)
    }
}

impl From<Option<bool>> for GVal {
    fn from(b: Option<bool>) -> GVal {
        b.map_or(GVal::None, GVal::Bool)
    }
}

impl GVal {
    pub fn list(v: Vec<Expr>) -> GVal {
        GVal::List(v.into_iter().map(GVal::Expr).collect())
    }

    pub fn tuple(v: Vec<Expr>) -> GVal {
        GVal::Tuple(v.into_iter().map(GVal::Expr).collect())
    }
}

// -- errors and warnings -----------------------------------------------------

/// The prefix of the message of an error the bindings raise as
/// `GeometryError` (a `ValueError`).
pub const GEOMETRY_ERROR: &str = "\u{1}GeometryError\u{1}";
/// The prefix of the message of an error the bindings raise as
/// `Undecidable` (a `ValueError`).
pub const UNDECIDABLE: &str = "\u{1}Undecidable\u{1}";

pub(crate) fn geometry_error(msg: impl std::fmt::Display) -> Error {
    Error::InvalidArgument(format!("{GEOMETRY_ERROR}{msg}"))
}

pub(crate) fn undecidable(msg: impl std::fmt::Display) -> Error {
    Error::InvalidArgument(format!("{UNDECIDABLE}{msg}"))
}

pub(crate) fn value_error(msg: impl Into<String>) -> Error {
    Error::InvalidArgument(msg.into())
}

pub(crate) fn type_error(msg: impl Into<String>) -> Error {
    Error::Type(msg.into())
}

pub(crate) fn not_implemented(msg: impl Into<String>) -> Error {
    Error::NotImplemented(msg.into())
}

/// The error for points whose equations `solve` can't solve. Its own message
/// shows an equation in symbols that the user has never seen.
pub(crate) fn unsolved(error: Error) -> Error {
    match error {
        Error::NotImplemented(_) => {
            not_implemented("the equations for the points that are asked for can't be solved")
        }
        error => error,
    }
}

thread_local! {
    static WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Whether warnings are waiting to be raised (see `crate::par`).
pub(crate) fn warnings_pending() -> bool {
    WARNINGS.with(|w| !w.borrow().is_empty())
}

/// `warnings.warn(msg)` (a `UserWarning`), raised by the bindings once the
/// call returns.
pub(crate) fn warn(msg: impl Into<String>) {
    install();
    WARNINGS.with(|w| w.borrow_mut().push(msg.into()));
}

/// The warnings issued since the last call.
pub fn take_warnings() -> Vec<String> {
    WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

// -- helpers -------------------------------------------------------------------

/// Python's truth value of an expression: numbers are true when nonzero,
/// `S.false` false, everything else true.
pub fn py_truthy(e: &Expr) -> bool {
    match e.node() {
        Node::Number(n) => !n.is_zero(),
        Node::Special(Special::False) => false,
        _ => true,
    }
}

/// SymPy's `fuzzy_bool` of an evaluated Boolean.
pub(crate) fn fuzzy(e: &Expr) -> Option<bool> {
    match e.node() {
        Node::Special(Special::True) => Some(true),
        Node::Special(Special::False) => Some(false),
        _ => None,
    }
}

/// Keyword arguments from Python.
pub type Kw = [(String, GArg)];

/// The keyword argument `name`, if given.
pub(crate) fn kwarg<'a>(kw: &'a Kw, name: &str) -> Option<&'a GArg> {
    kw.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

/// The keyword argument `name`, `GArg::None` if missing.
pub(crate) fn kwarg_or_none(kw: &Kw, name: &str) -> GArg {
    kwarg(kw, name).cloned().unwrap_or(GArg::None)
}

/// The random numbers of `random_point(seed)`: Python's `random` module
/// (seeded or not), supplied by the bindings.
pub trait GeomRng {
    /// `rng.random()`.
    fn random(&mut self) -> f64;
    /// `rng.gauss(mu, sigma)`.
    fn gauss(&mut self, mu: f64, sigma: f64) -> f64;
}

/// The message of an error the bindings turn into a `None` result
/// (`Triangle(sss=...)` of impossible sides).
pub const NONE_RESULT: &str = "\u{1}None\u{1}";

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootContextInternal {
    /// A geometry node, as given.
    fn geom(&self, g: GeomClass, args: Vec<Expr>) -> Expr;
    /// `simplify(e)`.
    fn gsimp(&self, e: &Expr) -> Result<Expr>;
    /// `bool(rel)`: the truth of a relational, a `TypeError` when unknown.
    fn gtruth(&self, rel: &Expr) -> Result<bool>;
    /// `a < b`, evaluated.
    fn glt(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a <= b`, evaluated.
    fn gle(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a > b`, evaluated.
    fn ggt(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a >= b`, evaluated.
    fn gge(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `bool(a < b)`.
    fn g_is_lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `bool(a > b)`.
    fn g_is_gt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `bool(a <= b)`.
    fn g_is_le(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `bool(a >= b)`.
    fn g_is_ge(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `min(a, b)` of Python on SymPy objects: `b if b < a else a`.
    fn gmin(&self, v: &[Expr]) -> Result<Expr>;
    /// `max(...)` of Python on SymPy objects.
    fn gmax(&self, v: &[Expr]) -> Result<Expr>;
    /// `abs(e)`.
    fn gabs(&self, e: &Expr) -> Result<Expr>;
    /// `S.Pi`.
    fn gpi(&self) -> Expr;
    /// `S.Infinity`.
    fn ginf(&self) -> Expr;
    /// `S.Half`.
    fn ghalf(&self) -> Expr;
    /// `sympify(arg)` of an argument.
    fn sympify_arg(&self, a: &GArg) -> Result<Expr>;
    /// `_symbol(name, real=True)`: a real symbol named `name`, or the
    /// symbol given.
    fn real_symbol(&self, a: &GArg, default: &str) -> Result<Expr>;
    /// A fresh `Dummy(name)`.
    fn plain_dummy(&self, name: &str) -> Expr;
    /// `Piecewise(*pairs)`.
    fn gpiecewise(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr>;
    /// `And(*args)`.
    fn gand(&self, args: Vec<Expr>) -> Result<Expr>;
    /// `Eq(a, b)`.
    fn geq(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `e.subs(old, new)`.
    fn gsubs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr>;
    /// `e.xreplace(map)`.
    fn gxreplace(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr>;
    /// The names of the free symbols of `e`.
    fn free_names(&self, e: &Expr) -> Vec<String>;
    /// `_symbol(parameter, real=True)`, refusing a name already among the
    /// free symbols of `e` (`arbitrary_point`).
    fn parameter_symbol(&self, e: &Expr, parameter: &GArg, default: &str) -> Result<Expr>;
}

impl RootContextInternal for crate::Context {
    fn geom(&self, g: GeomClass, args: Vec<Expr>) -> Expr {
        install();
        self.intern(Node::Compound(g.head(), args.into()))
    }
    fn gsimp(&self, e: &Expr) -> Result<Expr> {
        self.simplify(e, crate::build_simplify::SimplifyOpts::default())
    }
    fn gtruth(&self, rel: &Expr) -> Result<bool> {
        fuzzy(rel).ok_or_else(|| {
            type_error(format!(
                "cannot determine truth value of Relational: {}",
                crate::display::to_str(rel)
            ))
        })
    }
    fn glt(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::StrictLessThan, a, b)
    }
    fn gle(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::LessThan, a, b)
    }
    fn ggt(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::StrictGreaterThan, a, b)
    }
    fn gge(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::GreaterThan, a, b)
    }
    fn g_is_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.gtruth(&self.glt(a, b)?)
    }
    fn g_is_gt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.gtruth(&self.ggt(a, b)?)
    }
    fn g_is_le(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.gtruth(&self.gle(a, b)?)
    }
    fn g_is_ge(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.gtruth(&self.gge(a, b)?)
    }
    fn gmin(&self, v: &[Expr]) -> Result<Expr> {
        let mut m = v[0].clone();
        for x in &v[1..] {
            if self.g_is_lt(x, &m)? {
                m = x.clone();
            }
        }
        Ok(m)
    }
    fn gmax(&self, v: &[Expr]) -> Result<Expr> {
        let mut m = v[0].clone();
        for x in &v[1..] {
            if self.g_is_gt(x, &m)? {
                m = x.clone();
            }
        }
        Ok(m)
    }
    fn gabs(&self, e: &Expr) -> Result<Expr> {
        self.func(crate::expr::Func::Abs, std::slice::from_ref(e))
    }
    fn gpi(&self) -> Expr {
        self.special(Special::Pi)
    }
    fn ginf(&self) -> Expr {
        self.special(Special::Infinity)
    }
    fn ghalf(&self) -> Expr {
        self.rational(1, 2).expect("1/2")
    }
    fn sympify_arg(&self, a: &GArg) -> Result<Expr> {
        match a {
            GArg::Expr(e) => Ok(e.clone()),
            GArg::Seq(v) | GArg::List(v) => {
                let items = v
                    .iter()
                    .map(|x| self.sympify_arg(x))
                    .collect::<Result<Vec<_>>>()?;
                self.tuple(&items)
            }
            GArg::Bool(b) => Ok(self.boolean(*b)),
            GArg::None | GArg::Str(_) | GArg::Matrix(_) | GArg::Mapping(_) | GArg::Other(_) => {
                Err(Error::Type(format!(
                    "cannot sympify an object of type {}",
                    a.type_name()
                )))
            }
        }
    }
    fn real_symbol(&self, a: &GArg, default: &str) -> Result<Expr> {
        match a {
            GArg::None => self.symbol_with(default, &[(crate::assume::Fact::Real, true)]),
            GArg::Str(s) => self.symbol_with(s, &[(crate::assume::Fact::Real, true)]),
            GArg::Expr(e) if matches!(e.node(), Node::Symbol(_)) => Ok(e.clone()),
            _ => Err(value_error(format!(
                "symbol must be string for symbol name or Symbol, not {}",
                a.type_name()
            ))),
        }
    }
    fn plain_dummy(&self, name: &str) -> Expr {
        self.dummy(Some(name), &[], None)
            .expect("consistent assumptions")
    }
    fn gpiecewise(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
        let args = pairs
            .iter()
            .map(|(e, c)| self.expr_cond_pair_new(e, c))
            .collect::<Result<Vec<_>>>()?;
        self.func(crate::expr::Func::Piecewise, &args)
    }
    fn gand(&self, args: Vec<Expr>) -> Result<Expr> {
        self.logic_rebuild_pub(Compound::And, args)
    }
    fn geq(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::Equality, a, b)
    }
    fn gsubs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.subs(e, old, new)
    }
    fn gxreplace(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let mut map = crate::hash::ExprMap::default();
        for (a, b) in pairs {
            map.insert(a.clone(), b.clone());
        }
        Ok(crate::subs::xreplace(std::slice::from_ref(e), &map)?.remove(0))
    }
    fn free_names(&self, e: &Expr) -> Vec<String> {
        self.free_symbols(e)
            .iter()
            .filter_map(|s| match s.node() {
                Node::Symbol(s) => Some(s.name().to_string()),
                _ => None,
            })
            .collect()
    }
    fn parameter_symbol(&self, e: &Expr, parameter: &GArg, default: &str) -> Result<Expr> {
        let t = self.real_symbol(parameter, default)?;
        let name = match t.node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => unreachable!(),
        };
        if self.free_names(e).contains(&name) {
            return Err(value_error(format!(
                "\nSymbol {name} already appears in object and cannot be used as a\nparameter."
            )));
        }
        Ok(t)
    }
}
