//! `Ellipse(center, hradius, vradius)` and `Circle(center, radius)`
//! (`sympy/geometry/ellipse.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::RootofRootsContext as _;
use bela_polytools::prelude::RootsApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use super::point::PointKw;
use super::{
    GArg, GeomClass, GeomRng, Kw, class, fuzzy, geometry_error, is_point, kwarg, not_implemented,
    type_error, value_error,
};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use bela_solvers::solve::SolveFlags;
use bela_solvers::solve::SolveOutput;

use GeomClass as G;

fn is_circle(e: &Expr) -> bool {
    class(e) == Some(G::Circle)
}

/// `_not_a_coeff(expr)`: NaN, infinities and non-numbers aren't coefficients.
fn not_a_coeff(e: &Expr) -> bool {
    use crate::expr::Special;
    matches!(
        e.node(),
        Node::Special(
            Special::NaN | Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
        )
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EllipseContext {
    /// `Ellipse(center, hradius, vradius, eccentricity)`.
    fn ellipse_new(&self, center: &GArg, h: &GArg, v: &GArg, ecc: &GArg) -> Result<Expr>;
    /// `Circle(*args, **kwargs)`.
    fn circle_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr>;
    fn ellipse_center(&self, e: &Expr) -> Expr;
    fn ellipse_hradius(&self, e: &Expr) -> Expr;
    fn ellipse_vradius(&self, e: &Expr) -> Result<Expr>;
    /// `e.major` (`minor` with `minor`).
    fn ellipse_major_minor(&self, e: &Expr, minor: bool) -> Result<Expr>;
    /// `e.foci`.
    fn ellipse_foci(&self, e: &Expr) -> Result<Vec<Expr>>;
    fn ellipse_focus_distance(&self, e: &Expr) -> Result<Expr>;
    fn ellipse_eccentricity(&self, e: &Expr) -> Result<Expr>;
    /// `apoapsis` (`sign` 1), `periapsis` (-1).
    fn ellipse_apsis(&self, e: &Expr, sign: i64) -> Result<Expr>;
    fn ellipse_semilatus_rectum(&self, e: &Expr) -> Result<Expr>;
    fn ellipse_area(&self, e: &Expr) -> Result<Expr>;
    fn ellipse_bounds(&self, e: &Expr) -> Result<Vec<Expr>>;
    fn ellipse_circumference(&self, e: &Expr) -> Result<Expr>;
    /// `e.arbitrary_point(parameter)`.
    fn ellipse_arbitrary_point(&self, e: &Expr, parameter: &GArg) -> Result<Expr>;
    fn ellipse_plot_interval(&self, parameter: &GArg) -> Result<Vec<Expr>>;
    /// `e.equation(x, y, _slope)`.
    fn ellipse_equation(&self, e: &Expr, x: &GArg, y: &GArg, slope: &GArg) -> Result<Expr>;
    /// `e.evolute(x, y)`.
    fn ellipse_evolute(&self, e: &Expr, x: &GArg, y: &GArg) -> Result<Expr>;
    /// `p in e` (`Ellipse.__contains__`).
    fn ellipse_contains(&self, e: &Expr, o: &Expr) -> Result<bool>;
    /// `e.encloses_point(p)`.
    fn ellipse_encloses_point(&self, e: &Expr, p: &GArg) -> Result<Option<bool>>;
    /// `e.intersection(o)` (`[e]` when `o == e`; SymPy returns `e`).
    fn ellipse_intersection(&self, e: &Expr, o: &GArg) -> Result<Vec<Expr>>;
    /// `e.is_tangent(o)`.
    fn ellipse_is_tangent(&self, e: &Expr, o: &Expr) -> Result<bool>;
    /// `e.tangent_lines(p)`.
    fn ellipse_tangent_lines(&self, e: &Expr, p: &GArg) -> Result<Vec<Expr>>;
    /// `e.normal_lines(p, prec)`.
    fn ellipse_normal_lines(&self, e: &Expr, p: &GArg, prec: Option<i64>) -> Result<Vec<Expr>>;
    fn ellipse_auxiliary_circle(&self, e: &Expr) -> Result<Expr>;
    fn ellipse_director_circle(&self, e: &Expr) -> Result<Expr>;
    /// `e.random_point(seed)`.
    fn ellipse_random_point(&self, e: &Expr, rng: &mut dyn GeomRng) -> Result<Expr>;
    /// `e.reflect(line)`.
    fn ellipse_reflect(&self, e: &Expr, line: &Expr) -> Result<Expr>;
    /// `e.rotate(angle, pt)`.
    fn ellipse_rotate(&self, e: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr>;
    /// `e.scale(x, y, pt)`.
    fn ellipse_scale(&self, e: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr>;
    /// `e.second_moment_of_area(point)`.
    fn ellipse_second_moment_of_area(&self, e: &Expr, point: Option<&Expr>) -> Result<Vec<Expr>>;
    /// `e.section_modulus(point)`.
    fn ellipse_section_modulus(&self, e: &Expr, point: &GArg) -> Result<Vec<Expr>>;
    /// The `_svg` element of an ellipse.
    fn ellipse_svg(&self, e: &Expr, scale_factor: f64, fill: &str) -> Result<String>;
}

impl EllipseContext for crate::Context {
    fn ellipse_new(&self, center: &GArg, h: &GArg, v: &GArg, ecc: &GArg) -> Result<Expr> {
        let opt = |a: &GArg| -> Result<Option<Expr>> {
            if a.is_none() {
                Ok(None)
            } else {
                self.sympify_arg(a).map(Some)
            }
        };
        let (mut h, mut v) = (opt(h)?, opt(v)?);
        let center = if center.is_none() {
            self.pt_ints(&[0, 0])?
        } else {
            let n = match center {
                GArg::Seq(s) | GArg::List(s) => s.len(),
                GArg::Expr(e) => e.args().len(),
                _ => 0,
            };
            if n != 2 {
                return Err(value_error(
                    "The center of \"<class 'sympy.geometry.ellipse.Ellipse'>\" must be a two dimensional point",
                ));
            }
            self.to_point(center, Some(2))?
        };
        let ecc = opt(ecc)?;
        if [h.is_some(), v.is_some(), ecc.is_some()]
            .iter()
            .filter(|b| **b)
            .count()
            != 2
        {
            return Err(value_error(
                "\nExactly two arguments of \"hradius\", \"vradius\", and\n\"eccentricity\" must not be None.",
            ));
        }
        if let Some(e) = &ecc {
            if crate::assume::facts(e).negative() == Some(true) {
                return Err(geometry_error(
                    "Eccentricity of ellipse/circle should lie between [0, 1)",
                ));
            }
            let f = self.sqrt(&self.sub(&self.one(), &self.pow(e, &self.integer(2))?)?)?;
            if h.is_none() {
                h = Some(self.div(v.as_ref().expect("given"), &f)?);
            } else if v.is_none() {
                v = Some(self.mul([h.clone().expect("given"), f])?);
            }
        }
        let (h, v) = (h.expect("given"), v.expect("given"));
        self.ellipse_from(center, h, v)
    }
    fn circle_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr> {
        let evaluate = match kwarg(kw, "evaluate") {
            Some(a) => a.truthy(),
            None => super::point::global_evaluate(),
        };
        if args.len() == 1
            && let GArg::Expr(e) = &args[0]
            && !super::is_geom(e)
            && (crate::build::logic::is_expr(e)
                || matches!(e.node(), Node::Compound(Compound::Equality, _)))
        {
            let x = kwarg(kw, "x").cloned().unwrap_or(GArg::Str("x".into()));
            let y = kwarg(kw, "y").cloned().unwrap_or(GArg::Str("y".into()));
            let eq = self.expand(e)?;
            let equation = match eq.node() {
                Node::Compound(Compound::Equality, a) => self.sub(&a[0], &a[1])?,
                _ => eq,
            };
            let x = self.find_symbol(&x, &equation)?;
            let y = self.find_symbol(&y, &equation)?;
            let two = self.integer(2);
            let gens = [self.pow(&x, &two)?, self.pow(&y, &two)?, x, y];
            let not_circle = || geometry_error("The given equation is not that of a circle.");
            let Some(c) = self.linear_coeffs(&equation, &gens) else {
                return Err(not_circle());
            };
            let (a, b, cc, d, e) = (&c[0], &c[1], &c[2], &c[3], &c[4]);
            if a.is_zero() || b.is_zero() || a != b {
                return Err(not_circle());
            }
            let cx = self.div(&self.div(&self.neg(cc)?, a)?, &two)?;
            let cy = self.div(&self.div(&self.neg(d)?, b)?, &two)?;
            let r2 = self.sub(
                &self.add([self.pow(&cx, &two)?, self.pow(&cy, &two)?])?,
                &self.div(e, a)?,
            )?;
            let center = self.tuple(&[cx, cy])?;
            let r = self.sqrt(&r2)?;
            let kw = [("evaluate".to_string(), GArg::Bool(evaluate))];
            return self.circle_new(&[GArg::Expr(center), GArg::Expr(r)], &kw);
        }
        let pkw = PointKw {
            evaluate: Some(evaluate),
            dim: Some(2),
            ..PointKw::default()
        };
        let (c, r) = match args.len() {
            3 => {
                let pts = args
                    .iter()
                    .map(|a| self.gpoint_new(std::slice::from_ref(a), &pkw))
                    .collect::<Result<Vec<_>>>()?;
                let t = self.triangle_from_points(&pts)?;
                if class(&t) != Some(G::Triangle) {
                    return Ok(t);
                }
                (
                    self.triangle_circumcenter(&t)?,
                    self.triangle_circumradius(&t)?,
                )
            }
            2 => {
                let c = self.gpoint_new(std::slice::from_ref(&args[0]), &pkw)?;
                let pr = PointKw {
                    evaluate: Some(evaluate),
                    ..PointKw::default()
                };
                let r = match self.gpoint_new(&[args[1].clone(), GArg::Expr(self.zero())], &pr) {
                    Ok(p) => p.args()[0].clone(),
                    Err(Error::InvalidArgument(_)) => {
                        return Err(geometry_error(
                            "Circle with imaginary radius is not permitted",
                        ));
                    }
                    Err(e) => return Err(e),
                };
                (c, r)
            }
            _ => return Err(geometry_error("Circle.__new__ received unknown arguments")),
        };
        if r.is_zero() {
            return Ok(c);
        }
        Ok(self.geom(G::Circle, vec![c, r]))
    }
    fn ellipse_center(&self, e: &Expr) -> Expr {
        e.args()[0].clone()
    }
    fn ellipse_hradius(&self, e: &Expr) -> Expr {
        e.args()[1].clone()
    }
    fn ellipse_vradius(&self, e: &Expr) -> Result<Expr> {
        if is_circle(e) {
            return self.gabs(&e.args()[1]);
        }
        Ok(e.args()[2].clone())
    }
    fn ellipse_major_minor(&self, e: &Expr, minor: bool) -> Result<Expr> {
        let ab = &e.args()[1..];
        if ab.len() == 1 {
            return Ok(ab[0].clone());
        }
        let (a, b) = (&ab[0], &ab[1]);
        let o = if minor {
            self.glt(&self.sub(a, b)?, &self.zero())?
        } else {
            self.glt(&self.sub(b, a)?, &self.zero())?
        };
        match fuzzy(&o) {
            Some(true) => Ok(a.clone()),
            Some(false) => Ok(b.clone()),
            None if minor => self.ellipse_vradius(e),
            None => Ok(self.ellipse_hradius(e)),
        }
    }
    fn ellipse_foci(&self, e: &Expr) -> Result<Vec<Expr>> {
        let c = self.ellipse_center(e);
        let hr = self.ellipse_hradius(e);
        let vr = self.ellipse_vradius(e)?;
        if hr == vr {
            return Ok(vec![c.clone(), c]);
        }
        let two = self.integer(2);
        let major = self.major(e)?;
        let minor = self.minor(e)?;
        let fd = self.sqrt(&self.sub(&self.pow(&major, &two)?, &self.pow(&minor, &two)?)?)?;
        let nfd = self.neg(&fd)?;
        let z = self.zero();
        if hr == minor {
            return Ok(vec![
                self.padd(&c, &self.pt(vec![z.clone(), nfd])?)?,
                self.padd(&c, &self.pt(vec![z, fd])?)?,
            ]);
        }
        if hr == major {
            return Ok(vec![
                self.padd(&c, &self.pt(vec![nfd, z.clone()])?)?,
                self.padd(&c, &self.pt(vec![fd, z])?)?,
            ]);
        }
        Err(type_error("'NoneType' object is not subscriptable"))
    }
    fn ellipse_focus_distance(&self, e: &Expr) -> Result<Expr> {
        let f = self.ellipse_foci(e)?;
        self.point_distance(&self.ellipse_center(e), &GArg::Expr(f[0].clone()))
    }
    fn ellipse_eccentricity(&self, e: &Expr) -> Result<Expr> {
        self.div(&self.ellipse_focus_distance(e)?, &self.major(e)?)
    }
    fn ellipse_apsis(&self, e: &Expr, sign: i64) -> Result<Expr> {
        let ecc = self.ellipse_eccentricity(e)?;
        let f = self.add([self.one(), self.mul([self.integer(sign), ecc])?])?;
        self.mul([self.major(e)?, f])
    }
    fn ellipse_semilatus_rectum(&self, e: &Expr) -> Result<Expr> {
        let ecc = self.ellipse_eccentricity(e)?;
        let f = self.sub(&self.one(), &self.pow(&ecc, &self.integer(2))?)?;
        self.mul([self.major(e)?, f])
    }
    fn ellipse_area(&self, e: &Expr) -> Result<Expr> {
        let a = self.mul([
            self.mul([self.gpi(), self.ellipse_hradius(e)])?,
            self.ellipse_vradius(e)?,
        ])?;
        self.gsimp(&a)
    }
    fn ellipse_bounds(&self, e: &Expr) -> Result<Vec<Expr>> {
        let c = self.ellipse_center(e);
        let (h, v) = (self.ellipse_hradius(e), self.ellipse_vradius(e)?);
        let (cx, cy) = (&c.args()[0], &c.args()[1]);
        Ok(vec![
            self.sub(cx, &h)?,
            self.sub(cy, &v)?,
            self.add([cx.clone(), h])?,
            self.add([cy.clone(), v])?,
        ])
    }
    fn ellipse_circumference(&self, e: &Expr) -> Result<Expr> {
        let two = self.integer(2);
        if is_circle(e) {
            return self.mul([self.mul([two, self.gpi()])?, e.args()[1].clone()]);
        }
        let ecc = self.ellipse_eccentricity(e)?;
        let four = self.integer(4);
        if ecc.is_one() {
            return self.mul([four, self.major(e)?]);
        }
        if ecc.is_zero() {
            return self.mul([self.mul([two, self.gpi()])?, self.ellipse_hradius(e)]);
        }
        let ee = self.func(Func::EllipticE, &[self.pow(&ecc, &two)?])?;
        self.mul([self.mul([four, self.major(e)?])?, ee])
    }
    fn ellipse_arbitrary_point(&self, e: &Expr, parameter: &GArg) -> Result<Expr> {
        let t = self.parameter_symbol(e, parameter, "t")?;
        self.ellipse_point_at(e, &t)
    }
    fn ellipse_plot_interval(&self, parameter: &GArg) -> Result<Vec<Expr>> {
        let t = self.real_symbol(parameter, "t")?;
        Ok(vec![t, self.neg(&self.gpi())?, self.gpi()])
    }
    fn ellipse_equation(&self, e: &Expr, x: &GArg, y: &GArg, slope: &GArg) -> Result<Expr> {
        let x = self.real_symbol(x, "x")?;
        let y = self.real_symbol(y, "y")?;
        let slope = if slope.is_none() {
            None
        } else {
            Some(self.sympify_arg(slope)?)
        };
        self.ellipse_equation_xy(e, &x, &y, slope.as_ref())
    }
    fn ellipse_evolute(&self, e: &Expr, x: &GArg, y: &GArg) -> Result<Expr> {
        if e.args().len() != 3 {
            return Err(not_implemented(
                "Evolute of arbitrary Ellipse is not supported.",
            ));
        }
        let x = self.real_symbol(x, "x")?;
        let y = self.real_symbol(y, "y")?;
        let c = self.ellipse_center(e);
        let (h, v) = (self.ellipse_hradius(e), self.ellipse_vradius(e)?);
        let r23 = self.rational(2, 3)?;
        let two = self.integer(2);
        let t1 = self.pow(&self.mul([h.clone(), self.sub(&x, &c.args()[0])?])?, &r23)?;
        let t2 = self.pow(&self.mul([v.clone(), self.sub(&y, &c.args()[1])?])?, &r23)?;
        // The real value of the power for a tall ellipse too.
        let mut focal = self.sub(&self.pow(&h, &two)?, &self.pow(&v, &two)?)?;
        if crate::assume::facts(&focal).negative() == Some(true) {
            focal = self.neg(&focal)?;
        }
        let t3 = self.pow(&focal, &r23)?;
        self.sub(&self.add([t1, t2])?, &t3)
    }
    fn ellipse_contains(&self, e: &Expr, o: &Expr) -> Result<bool> {
        if is_point(o) {
            let x = self.real_dummy("ellipse_dummy");
            let y = self.real_dummy("ellipse_dummy");
            let eq = self.ellipse_equation_xy(e, &x, &y, None)?;
            let res = self.gsubs(&eq, &x, &o.args()[0])?;
            let res = self.gsubs(&res, &y, &o.args()[1])?;
            let s = self.gsimp(&res)?;
            let r = self.trigsimp(&s, "matching", false)?;
            return Ok(r.is_zero() && matches!(r.node(), Node::Number(crate::Number::Integer(_))));
        }
        if class(o).is_some_and(GeomClass::is_ellipse) {
            return Ok(e == o);
        }
        Ok(false)
    }
    fn ellipse_encloses_point(&self, e: &Expr, p: &GArg) -> Result<Option<bool>> {
        let p = self.to_point(p, Some(2))?;
        if self.ellipse_contains(e, &p)? {
            return Ok(Some(false));
        }
        let f = self.ellipse_foci(e)?;
        let pa = GArg::Expr(p.clone());
        let h1 = self.point_distance(&f[0], &pa)?;
        let h2 = self.point_distance(&f[1], &pa)?;
        let test = self.sub(
            &self.mul([self.integer(2), self.major(e)?])?,
            &self.add([h1, h2])?,
        )?;
        Ok(crate::assume::facts(&test).positive())
    }
    fn ellipse_intersection(&self, e: &Expr, o: &GArg) -> Result<Vec<Expr>> {
        let GArg::Expr(o) = o else {
            return Err(type_error(format!(
                "Intersection not handled for {}",
                o.type_name()
            )));
        };
        let g = class(o);
        if is_point(o) {
            return Ok(if self.ellipse_contains(e, o)? {
                vec![o.clone()]
            } else {
                vec![]
            });
        }
        let x = self.real_dummy("ellipse_dummy");
        let y = self.real_dummy("ellipse_dummy");
        match g {
            Some(G::Segment2D | G::Ray2D) => {
                let eq = self.ellipse_equation_xy(e, &x, &y, None)?;
                let line = self.line(&o.args()[0], &o.args()[1])?;
                let leq = self.line_equation_xy(&line, &x, &y)?;
                let sols = self.solve_set(vec![eq, leq], &[x, y])?;
                let mut out = vec![];
                for s in sols {
                    let p = self.pt(s)?;
                    if self.linear_in(o, &p)? {
                        out.push(p);
                    }
                }
                crate::order::ordered(&mut out);
                Ok(out)
            }
            Some(G::Polygon | G::Triangle | G::RegularPolygon) => {
                self.polygon_intersection(o, &GArg::Expr(e.clone()))
            }
            Some(G::Ellipse | G::Circle | G::Line2D) => {
                if o == e {
                    return Ok(vec![e.clone()]);
                }
                let eq = self.ellipse_equation_xy(e, &x, &y, None)?;
                let oeq = if g == Some(G::Line2D) {
                    self.line_equation_xy(o, &x, &y)?
                } else {
                    self.ellipse_equation_xy(o, &x, &y, None)?
                };
                let sols = self.solve_set(vec![eq, oeq], &[x, y])?;
                let mut out = sols
                    .into_iter()
                    .map(|s| self.pt(s))
                    .collect::<Result<Vec<_>>>()?;
                crate::order::ordered(&mut out);
                Ok(out)
            }
            Some(g) if g.is_a("LinearEntity3D") => Err(type_error(
                "Entity must be two dimensional, not three dimensional",
            )),
            _ => Err(type_error(format!(
                "Intersection not handled for {}",
                crate::order::class_name(o)
            ))),
        }
    }
    fn ellipse_is_tangent(&self, e: &Expr, o: &Expr) -> Result<bool> {
        let g = class(o);
        match g {
            Some(G::Point2D) => Ok(false),
            Some(G::Ellipse | G::Circle) => {
                if o == e {
                    return Ok(true);
                }
                let inter = self.ellipse_intersection(e, &GArg::Expr(o.clone()))?;
                if inter.is_empty() {
                    return Ok(false);
                }
                for i in &inter {
                    let a = self.ellipse_tangent_lines(e, &GArg::Expr(i.clone()))?;
                    let b = self.ellipse_tangent_lines(o, &GArg::Expr(i.clone()))?;
                    if !self.linear_equals(&a[0], &GArg::Expr(b[0].clone()))? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Some(G::Line2D) => {
                let hit = self.ellipse_intersection(e, &GArg::Expr(o.clone()))?;
                if hit.is_empty() {
                    return Ok(false);
                }
                if hit.len() == 1 {
                    return Ok(true);
                }
                self.point_equals(&hit[0], &GArg::Expr(hit[1].clone()))
            }
            Some(G::Segment2D | G::Ray2D) => {
                let inter = self.ellipse_intersection(e, &GArg::Expr(o.clone()))?;
                if inter.len() == 1 {
                    let t = self.ellipse_tangent_lines(e, &GArg::Expr(inter[0].clone()))?;
                    return self.linear_contains(&t[0], &GArg::Expr(o.clone()));
                }
                Ok(false)
            }
            Some(G::Polygon | G::Triangle | G::RegularPolygon) => {
                for s in self.polygon_sides(o)? {
                    if !self.ellipse_is_tangent(e, &s)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Some(g) if g.is_a("LinearEntity3D") || g == G::Point3D => Err(type_error(
                "Entity must be two dimensional, not three dimensional",
            )),
            _ => Err(type_error(format!(
                "Is_tangent not handled for {}",
                crate::order::class_name(o)
            ))),
        }
    }
    fn ellipse_tangent_lines(&self, e: &Expr, p: &GArg) -> Result<Vec<Expr>> {
        let p = self.to_point(p, Some(2))?;
        if self.ellipse_encloses_point(e, &GArg::Expr(p.clone()))? == Some(true) {
            return Ok(vec![]);
        }
        let two = self.integer(2);
        if self.ellipse_contains(e, &p)? {
            let delta = self.psub(&self.ellipse_center(e), &p)?;
            let rise = self.mul([
                self.pow(&self.ellipse_vradius(e)?, &two)?,
                delta.args()[0].clone(),
            ])?;
            let run = self.mul([
                self.neg(&self.pow(&self.ellipse_hradius(e), &two)?)?,
                delta.args()[1].clone(),
            ])?;
            let p2 = self.pt(vec![
                self.gsimp(&self.add([p.args()[0].clone(), run])?)?,
                self.gsimp(&self.add([p.args()[1].clone(), rise])?)?,
            ])?;
            return Ok(vec![self.line(&p, &p2)?]);
        }
        let f = self.ellipse_foci(e)?;
        let pa = GArg::Expr(p.clone());
        let maj = self.ellipse_hradius(e);
        let test = self.sub(
            &self.sub(
                &self.mul([two.clone(), maj])?,
                &self.point_distance(&f[0], &pa)?,
            )?,
            &self.point_distance(&f[1], &pa)?,
        )?;
        if crate::assume::is_number(&test) && crate::assume::facts(&test).positive() == Some(true) {
            return Ok(vec![]);
        }
        let x = self.real_dummy("ellipse_dummy");
        let y = self.real_dummy("ellipse_dummy");
        let eq = self.ellipse_equation_xy(e, &x, &y, None)?;
        let dydx = self.idiff_expr(&eq, &y, &x, 1)?;
        let xy = self.pt(vec![x.clone(), y.clone()])?;
        let slope = self.linear_slope(&self.line(&p, &xy)?)?;
        let tp = self.solve_tuples(vec![self.sub(&slope, &dydx)?, eq], &[x, y])?;
        let up = |d: [i64; 2]| -> Result<Expr> { self.padd(&p, &self.pt_ints(&d)?) };
        if tp.len() == 1 {
            if tp[0][0] == p.args()[0] || tp[0][1] == p.args()[1] {
                return Ok(vec![
                    self.line(&p, &up([1, 0])?)?,
                    self.line(&p, &up([0, 1])?)?,
                ]);
            }
            let q = self.pt(tp[0].clone())?;
            return Ok(vec![self.line(&p, &up([0, 1])?)?, self.line(&p, &q)?]);
        }
        // `tangent_points[0]`, `[1]`: no solution (a point at infinity, say)
        // is Python's IndexError.
        if tp.len() < 2 {
            return Err(Error::Index("list index out of range".into()));
        }
        let q0 = self.pt(tp[0].clone())?;
        let q1 = self.pt(tp[1].clone())?;
        Ok(vec![self.line(&p, &q0)?, self.line(&p, &q1)?])
    }
    fn ellipse_normal_lines(&self, e: &Expr, p: &GArg, prec: Option<i64>) -> Result<Vec<Expr>> {
        let p = self.to_point(p, Some(2))?;
        let c = self.ellipse_center(e);
        let mut rv = vec![];
        // In coordinates from the center, with radii a and b, the normal at
        // (X, Y) goes through (u, v) when Y*b^2*(X - u) = X*a^2*(Y - v).
        let u = self.sub(&p.args()[0], &c.args()[0])?;
        let v = self.sub(&p.args()[1], &c.args()[1])?;
        let two = self.integer(2);
        let a2 = self.pow(&self.ellipse_hradius(e), &two)?;
        let b2 = self.pow(&self.ellipse_vradius(e)?, &two)?;
        let excess = self.gsimp(&self.sub(&a2, &b2)?)?;
        let on_axis = [
            p.args()[0] == c.args()[0] || self.vanishes(&u)? == Some(true),
            p.args()[1] == c.args()[1] || self.vanishes(&v)? == Some(true),
        ];
        if on_axis[0] {
            rv.push(self.line_slope(&c, &self.ginf())?);
        }
        if on_axis[1] {
            rv.push(self.line_slope(&c, &self.zero())?);
        }
        if on_axis[0] || on_axis[1] {
            // On one axis there can be two more, symmetric to it, with their
            // feet at one coordinate a^2*u/(a^2 - b^2) or -b^2*v/(a^2 - b^2).
            if on_axis != [true, true] && !excess.is_zero() {
                let (w, r2, s2, at) = if on_axis[1] {
                    (
                        &u,
                        &a2,
                        &b2,
                        self.div(&self.mul([a2.clone(), u.clone()])?, &excess)?,
                    )
                } else {
                    let foot = self.div(&self.mul([b2.clone(), v.clone()])?, &excess)?;
                    (&v, &b2, &a2, self.neg(&foot)?)
                };
                // 1 - (at/r)^2, whose sign says whether the feet exist.
                let ratio = self.div(&self.pow(&at, &two)?, r2)?;
                let room = self.gsimp(&self.sub(&self.one(), &ratio)?)?;
                let exists = crate::assume::facts(&room).positive();
                if exists.is_none() {
                    return Err(not_implemented(
                        "the number of normal lines through this point is not known",
                    ));
                }
                if exists == Some(true) {
                    let other = self.gsimp(&self.sqrt(&self.mul([s2.clone(), room])?)?)?;
                    let run = self.gsimp(&self.sub(&at, w)?)?;
                    for other in [self.neg(&other)?, other] {
                        let slope = if on_axis[1] {
                            self.div(&other, &run)?
                        } else {
                            self.div(&run, &other)?
                        };
                        let slope = self.gsimp(&slope)?;
                        rv.push(self.line_slope(&p, &slope)?);
                    }
                }
            }
            if let Some(n) = prec {
                return rv.iter().map(|l| self.geom_evalf(l, n)).collect();
            }
            return Ok(rv);
        }
        let x = self.real_dummy("ellipse_dummy");
        let y = self.real_dummy("ellipse_dummy");
        let eq = self.ellipse_equation_xy(e, &x, &y, None)?;
        let dydx = self.idiff_expr(&eq, &y, &x, 1)?;
        let norm = self.div(&self.integer(-1), &dydx)?;
        // Each foot has one Y for its X: Y = b^2*v*X / (a^2*u - (a^2 - b^2)*X).
        let from_center = self.sub(&x, &c.args()[0])?;
        let below = self.sub(
            &self.mul([a2.clone(), u.clone()])?,
            &self.mul([excess.clone(), from_center.clone()])?,
        )?;
        let y_of_x = self.add([
            c.args()[1].clone(),
            self.div(&self.mul([b2.clone(), v.clone(), from_center])?, &below)?,
        ])?;
        let xeq = self.gsubs(&eq, &y, &y_of_x)?;
        let xeq = self.expand(&self.numer_denom(&self.together(&xeq)?)?.0)?;
        if self.free_symbols(&xeq).len() != 1 {
            return Err(not_implemented(
                "intersections for the general ellipse are not supported",
            ));
        }
        let xsol = match self
            .poly_new(&xeq, std::slice::from_ref(&x), None)
            .and_then(|poly| self.rootof_real_roots(&poly, true))
        {
            Ok(v) => v,
            Err(Error::Polynomial(_) | Error::NotImplemented(_) | Error::Unsupported(_)) => {
                let sols = self.vsolve_default(&xeq, &x)?;
                self.nsort(&sols, true)?.0
            }
            Err(err) => return Err(err),
        };
        let mut points: Vec<Expr> = vec![];
        for i in &xsol {
            let yy = self.gsimp(&self.gsubs(&y_of_x, &x, i)?)?;
            let foot = self.pt(vec![i.clone(), yy])?;
            if !points.contains(&foot) {
                points.push(foot);
            }
        }
        if excess.is_zero() {
            // The two feet on a circle are opposite, on one line.
            points.truncate(1);
        }
        let mut slopes = vec![];
        for pt in &points {
            let s = self.gsubs(&norm, &x, &pt.args()[0])?;
            slopes.push(self.gsubs(&s, &y, &pt.args()[1])?);
        }
        if let Some(n) = prec {
            points = points
                .iter()
                .map(|pt| self.point_evalf(pt, n))
                .collect::<Result<_>>()?;
            slopes = slopes
                .iter()
                .map(|s| {
                    if not_a_coeff(s) {
                        Ok(s.clone())
                    } else {
                        self.gevalf(s, n)
                    }
                })
                .collect::<Result<_>>()?;
        }
        points
            .iter()
            .zip(&slopes)
            .map(|(pt, s)| self.line_slope(pt, s))
            .collect()
    }
    fn ellipse_auxiliary_circle(&self, e: &Expr) -> Result<Expr> {
        let m = self.func(
            Func::Max,
            &[self.ellipse_hradius(e), self.ellipse_vradius(e)?],
        )?;
        self.circle2(&self.ellipse_center(e), &m)
    }
    fn ellipse_director_circle(&self, e: &Expr) -> Result<Expr> {
        let two = self.integer(2);
        let r = self.sqrt(&self.add([
            self.pow(&self.ellipse_hradius(e), &two)?,
            self.pow(&self.ellipse_vradius(e)?, &two)?,
        ])?)?;
        self.circle2(&self.ellipse_center(e), &r)
    }
    fn ellipse_random_point(&self, e: &Expr, rng: &mut dyn GeomRng) -> Result<Expr> {
        let t = self.real_symbol(&GArg::None, "t")?;
        let ap = self.ellipse_point_at(e, &t)?;
        let (x, y) = (ap.args()[0].clone(), ap.args()[1].clone());
        let r = self.rational_from_f64(rng.random())?;
        let c = self.sub(&self.mul([self.integer(2), r])?, &self.one())?;
        let s = self.sqrt(&self.sub(&self.one(), &self.pow(&c, &self.integer(2))?)?)?;
        let cos = self.func(Func::Cos, std::slice::from_ref(&t))?;
        let sin = self.func(Func::Sin, std::slice::from_ref(&t))?;
        self.pt(vec![self.gsubs(&x, &cos, &c)?, self.gsubs(&y, &sin, &s)?])
    }
    fn ellipse_reflect(&self, e: &Expr, line: &Expr) -> Result<Expr> {
        let c = self.entity_reflect(&self.ellipse_center(e), line)?;
        if is_circle(e) {
            return self.circle2(&c, &self.neg(&e.args()[1])?);
        }
        let slope = self.linear_slope(line)?;
        if slope.is_zero() || slope == self.ginf() {
            return self.ellipse_from(
                c,
                self.neg(&self.ellipse_hradius(e))?,
                self.ellipse_vradius(e)?,
            );
        }
        let x = self.unique_real_symbol("x", &[e.clone(), line.clone()]);
        let y = self.unique_real_symbol("y", &[e.clone(), line.clone()]);
        let expr = self.ellipse_equation_xy(e, &x, &y, None)?;
        let p = self.entity_reflect(&self.pt(vec![x.clone(), y.clone()])?, line)?;
        let result = self.subs_simultaneous(
            &expr,
            &[
                (x.clone(), p.args()[0].clone()),
                (y.clone(), p.args()[1].clone()),
            ],
        )?;
        Err(not_implemented(format!(
            "\nGeneral Ellipse is not supported but the equation of the reflected\nEllipse is given by the zeros of: f({}, {}) = {}",
            crate::display::to_str(&x),
            crate::display::to_str(&y),
            crate::display::to_str(&result)
        )))
    }
    fn ellipse_rotate(&self, e: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr> {
        let h = self.ellipse_hradius(e);
        let v = self.ellipse_vradius(e)?;
        let c = self.ellipse_center(e);
        if h == v {
            return self.circle2(&self.point2d_rotate(&c, angle, pt)?, &h);
        }
        let k = self.div(angle, &self.gpi())?;
        if crate::assume::facts(&k).integer() == Some(true) {
            return self.entity_rotate_args(e, angle, pt);
        }
        let k2 = self.mul([self.integer(2), k])?;
        if crate::assume::facts(&k2).integer() == Some(true) {
            return self.ellipse_from(self.point2d_rotate(&c, angle, pt)?, v, h);
        }
        Err(not_implemented(
            "Only rotations of pi/2 are currently supported for Ellipse.",
        ))
    }
    fn ellipse_scale(&self, e: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr> {
        let c = self.ellipse_center(e);
        if pt.truthy() {
            return self.scale_about(e, x, y, pt);
        }
        if is_circle(e) {
            let c = self.point2d_scale(&c, x, y, &GArg::None)?;
            let (ax, ay) = (self.gabs(x)?, self.gabs(y)?);
            let r = e.args()[1].clone();
            if ax == ay {
                return self.circle2(&c, &self.mul([ax, r])?);
            }
            return self.ellipse_from(c, self.mul([r.clone(), ax])?, self.mul([r, ay])?);
        }
        let h = self.mul([self.ellipse_hradius(e), x.clone()])?;
        let v = self.mul([self.ellipse_vradius(e)?, y.clone()])?;
        self.ellipse_from(self.point2d_scale(&c, x, y, &GArg::None)?, h, v)
    }
    fn ellipse_second_moment_of_area(&self, e: &Expr, point: Option<&Expr>) -> Result<Vec<Expr>> {
        let (h, v) = (self.ellipse_hradius(e), self.ellipse_vradius(e)?);
        let (three, four) = (self.integer(3), self.integer(4));
        let ixx = self.div(
            &self.mul([self.mul([self.gpi(), h.clone()])?, self.pow(&v, &three)?])?,
            &four,
        )?;
        let iyy = self.div(
            &self.mul([self.mul([self.gpi(), self.pow(&h, &three)?])?, v])?,
            &four,
        )?;
        let ixy = self.zero();
        let Some(p) = point else {
            return Ok(vec![ixx, iyy, ixy]);
        };
        let c = self.ellipse_center(e);
        let area = self.ellipse_area(e)?;
        let two = self.integer(2);
        let dx = self.sub(&p.args()[0], &c.args()[0])?;
        let dy = self.sub(&p.args()[1], &c.args()[1])?;
        Ok(vec![
            self.add([ixx, self.mul([area.clone(), self.pow(&dy, &two)?])?])?,
            self.add([iyy, self.mul([area.clone(), self.pow(&dx, &two)?])?])?,
            self.add([ixy, self.mul([self.mul([area, dx])?, dy])?])?,
        ])
    }
    fn ellipse_section_modulus(&self, e: &Expr, point: &GArg) -> Result<Vec<Expr>> {
        let c = self.ellipse_center(e);
        let (xc, yc) = (&c.args()[0], &c.args()[1]);
        let (x, y) = if point.is_none() {
            let b = self.ellipse_bounds(e)?;
            (
                self.gmax(&[self.sub(xc, &b[0])?, self.sub(&b[2], xc)?])?,
                self.gmax(&[self.sub(yc, &b[1])?, self.sub(&b[3], yc)?])?,
            )
        } else {
            let p = self.to_point(point, Some(2))?;
            (self.sub(&p.args()[0], xc)?, self.sub(&p.args()[1], yc)?)
        };
        let sm = self.ellipse_second_moment_of_area(e, None)?;
        Ok(vec![self.div(&sm[0], &y)?, self.div(&sm[1], &x)?])
    }
    fn ellipse_svg(&self, e: &Expr, scale_factor: f64, fill: &str) -> Result<String> {
        let c = self.point_evalf(&self.ellipse_center(e), 15)?;
        let h = self.gevalf(&self.ellipse_hradius(e), 15)?;
        let v = self.gevalf(&self.ellipse_vradius(e)?, 15)?;
        let s = crate::display::to_str;
        Ok(format!(
            "<ellipse fill=\"{fill}\" stroke=\"#555555\" stroke-width=\"{}\" opacity=\"0.6\" cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"/>",
            super::linear::methods::py_float(2.0 * scale_factor),
            s(&c.args()[0]),
            s(&c.args()[1]),
            s(&h),
            s(&v)
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait EllipseContextInternal {
    /// `Ellipse(center, h, v)` of a point and two expressions.
    fn ellipse_from(&self, center: Expr, h: Expr, v: Expr) -> Result<Expr>;
    /// `Circle(c, r)` of a point and an expression.
    fn circle2(&self, c: &Expr, r: &Expr) -> Result<Expr>;
    fn major(&self, e: &Expr) -> Result<Expr>;
    fn minor(&self, e: &Expr) -> Result<Expr>;
    fn ellipse_point_at(&self, e: &Expr, t: &Expr) -> Result<Expr>;
    fn ellipse_equation_xy(
        &self,
        e: &Expr,
        x: &Expr,
        y: &Expr,
        slope: Option<&Expr>,
    ) -> Result<Expr>;
    /// `solve(eqs, syms, set=True)[1]`: the solutions as tuples.
    fn solve_set(&self, eqs: Vec<Expr>, syms: &[Expr]) -> Result<Vec<Vec<Expr>>>;
    /// `solve(eqs, syms)` as a list of tuples.
    fn solve_tuples(&self, eqs: Vec<Expr>, syms: &[Expr]) -> Result<Vec<Vec<Expr>>>;
    /// `uniquely_named_symbol(name, exprs, modify=lambda s: '_' + s,
    /// real=True)`.
    fn unique_real_symbol(&self, name: &str, exprs: &[Expr]) -> Expr;
    /// `e.subs(pairs, simultaneous=True)`.
    fn subs_simultaneous(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr>;
}

impl EllipseContextInternal for crate::Context {
    fn ellipse_from(&self, center: Expr, h: Expr, v: Expr) -> Result<Expr> {
        if h == v {
            return self.circle2(&center, &h);
        }
        if h.is_zero() || v.is_zero() {
            let (cx, cy) = (&center.args()[0], &center.args()[1]);
            let a = self.pt(vec![self.sub(cx, &h)?, self.sub(cy, &v)?])?;
            let b = self.pt(vec![
                self.add([cx.clone(), h.clone()])?,
                self.add([cy.clone(), v.clone()])?,
            ])?;
            return self.segment(&a, &b);
        }
        if crate::assume::facts(&h).real() == Some(false)
            || crate::assume::facts(&v).real() == Some(false)
        {
            return Err(geometry_error(
                "Invalid value encountered when computing hradius / vradius.",
            ));
        }
        Ok(self.geom(G::Ellipse, vec![center, h, v]))
    }
    fn circle2(&self, c: &Expr, r: &Expr) -> Result<Expr> {
        self.circle_new(&[GArg::Expr(c.clone()), GArg::Expr(r.clone())], &[])
    }
    fn major(&self, e: &Expr) -> Result<Expr> {
        self.ellipse_major_minor(e, false)
    }
    fn minor(&self, e: &Expr) -> Result<Expr> {
        self.ellipse_major_minor(e, true)
    }
    fn ellipse_point_at(&self, e: &Expr, t: &Expr) -> Result<Expr> {
        let c = self.ellipse_center(e);
        let cos = self.func(Func::Cos, std::slice::from_ref(t))?;
        let sin = self.func(Func::Sin, std::slice::from_ref(t))?;
        self.pt(vec![
            self.add([
                c.args()[0].clone(),
                self.mul([self.ellipse_hradius(e), cos])?,
            ])?,
            self.add([
                c.args()[1].clone(),
                self.mul([self.ellipse_vradius(e)?, sin])?,
            ])?,
        ])
    }
    fn ellipse_equation_xy(
        &self,
        e: &Expr,
        x: &Expr,
        y: &Expr,
        slope: Option<&Expr>,
    ) -> Result<Expr> {
        let c = self.ellipse_center(e);
        let two = self.integer(2);
        let dx = self.sub(x, &c.args()[0])?;
        let dy = self.sub(y, &c.args()[1])?;
        if is_circle(e) {
            let t1 = self.pow(&dx, &two)?;
            let t2 = self.pow(&dy, &two)?;
            return self.sub(&self.add([t1, t2])?, &self.pow(&self.major(e)?, &two)?);
        }
        if let Some(m) = slope {
            let big_l = self.pow(&self.sub(&dy, &self.mul([m.clone(), dx.clone()])?)?, &two)?;
            let l = self.pow(&self.add([self.mul([m.clone(), dy])?, dx])?, &two)?;
            let h = self.add([self.one(), self.pow(m, &two)?])?;
            let b = self.mul([h.clone(), self.pow(&self.major(e)?, &two)?])?;
            let a = self.mul([h, self.pow(&self.minor(e)?, &two)?])?;
            return self.add([self.div(&l, &b)?, self.div(&big_l, &a)?, self.integer(-1)]);
        }
        let t1 = self.pow(&self.div(&dx, &self.ellipse_hradius(e))?, &two)?;
        let t2 = self.pow(&self.div(&dy, &self.ellipse_vradius(e)?)?, &two)?;
        self.add([t1, t2, self.integer(-1)])
    }
    fn solve_set(&self, eqs: Vec<Expr>, syms: &[Expr]) -> Result<Vec<Vec<Expr>>> {
        let flags = SolveFlags {
            set: true,
            ..SolveFlags::default()
        };
        let solve = || self.solve(eqs, false, syms.to_vec(), true, flags);
        let solved = bela_core::interrupt::stoppable(solve).inspect_err(|_| {
            // What was cut short may have left an error behind.
            let _ = bela_core::build::take_pending_error();
        })?;
        match solved.map_err(crate::unsolved)? {
            SolveOutput::Set(_, v) => Ok(v),
            _ => Ok(vec![]),
        }
    }
    fn solve_tuples(&self, eqs: Vec<Expr>, syms: &[Expr]) -> Result<Vec<Vec<Expr>>> {
        let solved = self.solve(eqs, false, syms.to_vec(), true, SolveFlags::default());
        match solved.map_err(crate::unsolved)? {
            SolveOutput::Tuples(v) => Ok(v),
            SolveOutput::Dicts(v) => Ok(v
                .iter()
                .map(|d| {
                    syms.iter()
                        .map(|s| bela_solvers::solve::sol_get(d, s))
                        .collect()
                })
                .collect()),
            SolveOutput::Dict(d) => Ok(vec![
                syms.iter()
                    .map(|s| bela_solvers::solve::sol_get(&d, s))
                    .collect(),
            ]),
            _ => Ok(vec![]),
        }
    }
    fn unique_real_symbol(&self, name: &str, exprs: &[Expr]) -> Expr {
        let mut names = vec![];
        for e in exprs {
            names.extend(self.free_names(e));
        }
        let mut n = name.to_string();
        while names.contains(&n) {
            n = format!("_{n}");
        }
        self.symbol_with(&n, &[(crate::assume::Fact::Real, true)])
            .expect("consistent")
    }
    fn subs_simultaneous(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let dummies: Vec<Expr> = pairs.iter().map(|_| self.plain_dummy("subs")).collect();
        let mut r = e.clone();
        for ((old, _), d) in pairs.iter().zip(&dummies) {
            r = self.gsubs(&r, old, d)?;
        }
        for ((_, new), d) in pairs.iter().zip(&dummies) {
            r = self.gsubs(&r, d, new)?;
        }
        Ok(r)
    }
}
