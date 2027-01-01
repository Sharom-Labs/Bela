//! `Plane(p1, Tuple(*normal_vector))` (`sympy/geometry/plane.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use super::linear::methods::cross;
use super::point::seq_items;
use super::{
    GArg, GeomClass, GeomRng, Kw, class, is_geom, is_point, kwarg, undecidable, value_error,
};
use crate::error::{Error, Result};
use crate::expr::{Expr, Func};

use GeomClass as G;

/// A missing symbol name: the default.
fn or_default(a: &GArg, name: &str) -> GArg {
    if a.truthy() {
        a.clone()
    } else {
        GArg::Str(name.into())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PlaneContext {
    /// `Plane(p1, a=None, b=None, **kwargs)`.
    fn plane_new(&self, p1: &GArg, a: &GArg, b: &GArg, kw: &Kw) -> Result<Expr>;
    /// `p.equation(x, y, z)`.
    fn plane_equation(&self, p: &Expr, x: &GArg, y: &GArg, z: &GArg) -> Result<Expr>;
    /// `o in p` (`Plane.__contains__`).
    fn plane_contains(&self, p: &Expr, o: &GArg) -> Result<bool>;
    /// `p.angle_between(o)`.
    fn plane_angle_between(&self, p: &Expr, o: &Expr) -> Result<Option<Expr>>;
    /// `p.arbitrary_point(u, v)`.
    fn plane_arbitrary_point(&self, p: &Expr, u: &GArg, v: &GArg) -> Result<Expr>;
    /// `Plane.are_concurrent(*planes)`.
    fn plane_are_concurrent(&self, planes: &[Expr]) -> Result<bool>;
    /// `p.distance(o)`.
    fn plane_distance(&self, p: &Expr, o: &GArg) -> Result<Expr>;
    /// `p.equals(o)`.
    fn plane_equals(&self, p: &Expr, o: &GArg) -> Result<bool>;
    /// `p.intersection(o)`.
    fn plane_intersection(&self, p: &Expr, o: &GArg) -> Result<Vec<Expr>>;
    /// `p.is_coplanar(o)`.
    fn plane_is_coplanar(&self, p: &Expr, o: &Expr) -> Result<Option<bool>>;
    /// `p.is_parallel(l)`.
    fn plane_is_parallel(&self, p: &Expr, l: &Expr) -> Result<Option<bool>>;
    /// `p.is_perpendicular(l)`.
    fn plane_is_perpendicular(&self, p: &Expr, l: &Expr) -> Result<bool>;
    /// `p.parallel_plane(pt)`.
    fn plane_parallel_plane(&self, p: &Expr, pt: &GArg) -> Result<Expr>;
    /// `p.perpendicular_line(pt)`.
    fn plane_perpendicular_line(&self, p: &Expr, pt: &GArg) -> Result<Expr>;
    /// `p.perpendicular_plane(*pts)`.
    fn plane_perpendicular_plane(&self, p: &Expr, pts: &[GArg]) -> Result<Expr>;
    /// `p.projection_line(line)`.
    fn plane_projection_line(&self, p: &Expr, line: &Expr) -> Result<Expr>;
    /// `p.projection(pt)`.
    fn plane_projection(&self, p: &Expr, pt: &GArg) -> Result<Expr>;
    /// `p.random_point(seed)`.
    fn plane_random_point(&self, p: &Expr, rng: &mut dyn GeomRng) -> Result<Expr>;
    /// `p.parameter_value(other, u, v)`.
    fn plane_parameter_value(
        &self,
        p: &Expr,
        other: &GArg,
        u: &GArg,
        v: &GArg,
    ) -> Result<crate::GVal>;
}

impl PlaneContext for crate::Context {
    fn plane_new(&self, p1: &GArg, a: &GArg, b: &GArg, kw: &Kw) -> Result<Expr> {
        let p1 = self.to_point(p1, Some(3))?;
        let normal = if a.truthy() && b.truthy() {
            let p2 = self.to_point(a, Some(3))?;
            let p3 = self.to_point(b, Some(3))?;
            if self.collinear(&[p1.clone(), p2.clone(), p3.clone()])? {
                return Err(value_error("Enter three non-collinear points"));
            }
            let a = self.point_direction_ratio(&p1, &p2)?;
            let b = self.point_direction_ratio(&p1, &p3)?;
            cross(self, &a, &b)?
        } else {
            let a = kwarg(kw, "normal_vector")
                .cloned()
                .unwrap_or_else(|| a.clone());
            let evaluate = kwarg(kw, "evaluate").is_none_or(GArg::truthy);
            let items = match &a {
                GArg::Matrix(m) => Some(m.data.iter().cloned().map(GArg::Expr).collect()),
                _ => seq_items(&a),
            };
            let normal = match items {
                Some(v) if v.len() == 3 => {
                    if evaluate {
                        self.gpoint_new(&[GArg::Seq(v)], &super::point::PointKw::dim(3))?
                            .args()
                            .to_vec()
                    } else {
                        v.iter()
                            .map(|x| self.sympify_arg(x))
                            .collect::<Result<_>>()?
                    }
                }
                _ => {
                    return Err(value_error(
                        "\nEither provide 3 3D points or a point with a\nnormal vector expressed as a sequence of length 3",
                    ));
                }
            };
            if normal
                .iter()
                .all(|c| crate::assume::facts(c).zero() == Some(true))
            {
                return Err(value_error("Normal vector cannot be zero vector"));
            }
            normal
        };
        Ok(self.geom(G::Plane, vec![p1, self.tuple(&normal)?]))
    }
    fn plane_equation(&self, p: &Expr, x: &GArg, y: &GArg, z: &GArg) -> Result<Expr> {
        // Explicit coordinate variables must not capture parameters of the
        // plane; otherwise even a genuine plane can yield the equation 0.
        let free = self.free_symbols(p);
        for coord in [x, y, z] {
            if let GArg::Expr(e) = coord
                && free.contains(e)
            {
                return Err(value_error(
                    "Provided symbols clash with symbols used to define the plane",
                ));
            }
        }
        let sym = |a: &GArg, n: &str| -> Result<Expr> {
            if a.truthy() {
                self.sympify_arg(a)
            } else {
                self.symbol_with(n, &[(crate::assume::Fact::Real, true)])
            }
        };
        let (x, y, z) = (sym(x, "x")?, sym(y, "y")?, sym(z, "z")?);
        self.plane_equation_xyz(p, &x, &y, &z)
    }
    fn plane_contains(&self, p: &Expr, o: &GArg) -> Result<bool> {
        let x = self.plain_dummy("plane_dummy");
        let y = self.plain_dummy("plane_dummy");
        let z = self.plain_dummy("plane_dummy");
        let k = self.plane_equation_xyz(p, &x, &y, &z)?;
        if let GArg::Expr(e) = o
            && class(e).is_some_and(GeomClass::is_linear)
        {
            let t = self.plain_dummy("plane_dummy");
            let ap = self.linear_point_at(e, &t)?;
            let d = self.as_point(&ap, Some(3))?;
            let d = self.pt3(d.args().to_vec())?;
            let e = self.gsubs_seq(
                &k,
                &[
                    (x, d.args()[0].clone()),
                    (y, d.args()[1].clone()),
                    (z, d.args()[2].clone()),
                ],
            )?;
            return Ok(self.equals(&e, &self.zero())? == Some(true));
        }
        let pt = match o {
            GArg::Expr(e) if is_geom(e) && !is_point(e) => return Ok(false),
            _ => match self.to_point(o, Some(3)) {
                Ok(q) => q,
                Err(Error::Type(_) | Error::RelationalTruth(_)) => return Ok(false),
                Err(e) => return Err(e),
            },
        };
        let d = self.gxreplace(
            &k,
            &[
                (x, pt.args()[0].clone()),
                (y, pt.args()[1].clone()),
                (z, pt.args()[2].clone()),
            ],
        )?;
        Ok(self.equals(&d, &self.zero())? == Some(true))
    }
    fn plane_angle_between(&self, p: &Expr, o: &Expr) -> Result<Option<Expr>> {
        let other: Vec<Expr> = match class(o) {
            Some(g) if g.is_a("LinearEntity3D") => self.linear_direction_ratio(o)?,
            Some(G::Plane) => Self::plane_nv(o).to_vec(),
            _ => return Ok(None),
        };
        let a = Self::plane_nv(p);
        let c = self.dot3(a, &other)?;
        let two = self.integer(2);
        let norm = |v: &[Expr]| -> Result<Expr> {
            let mut s = self.zero();
            for i in v {
                s = self.add([s, self.pow(i, &two)?])?;
            }
            self.sqrt(&s)
        };
        let d = norm(a)?;
        let e = norm(&other)?;
        let f = if class(o) == Some(G::Plane) {
            Func::Acos
        } else {
            Func::Asin
        };
        self.func(f, &[self.div(&c, &self.mul([d, e])?)?]).map(Some)
    }
    fn plane_arbitrary_point(&self, p: &Expr, u: &GArg, v: &GArg) -> Result<Expr> {
        let circle = v.is_none();
        let (u, v) = if circle {
            (self.real_symbol(&or_default(u, "t"), "t")?, None)
        } else {
            (
                self.real_symbol(&or_default(u, "u"), "u")?,
                Some(self.real_symbol(&or_default(v, "v"), "v")?),
            )
        };
        let n = Self::plane_nv(p);
        let (x, y) = (&n[0], &n[1]);
        let a = p.args()[0].args();
        let zero = |e: &Expr| crate::assume::facts(e).zero() == Some(true);
        let v1 = if zero(x) && zero(y) {
            vec![self.one(), self.zero(), self.zero()]
        } else {
            vec![self.neg(y)?, x.clone(), self.zero()]
        };
        let v2 = cross(self, n, &v1)?;
        let two = self.integer(2);
        let p = if circle {
            let unit = |w: &[Expr]| -> Result<Vec<Expr>> {
                let mut s = self.zero();
                for i in w {
                    s = self.add([s, self.pow(i, &two)?])?;
                }
                let l = self.sqrt(&s)?;
                w.iter().map(|i| self.div(i, &l)).collect()
            };
            let v1 = unit(&v1)?;
            let v2 = unit(&v2)?;
            let cos = self.func(Func::Cos, std::slice::from_ref(&u))?;
            let sin = self.func(Func::Sin, std::slice::from_ref(&u))?;
            (0..3)
                .map(|i| {
                    self.add([
                        a[i].clone(),
                        self.mul([v1[i].clone(), cos.clone()])?,
                        self.mul([v2[i].clone(), sin.clone()])?,
                    ])
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            let v = v.expect("given");
            (0..3)
                .map(|i| {
                    self.add([
                        a[i].clone(),
                        self.mul([v1[i].clone(), u.clone()])?,
                        self.mul([v2[i].clone(), v.clone()])?,
                    ])
                })
                .collect::<Result<Vec<_>>>()?
        };
        self.pt3(p)
    }
    fn plane_are_concurrent(&self, planes: &[Expr]) -> Result<bool> {
        let planes = super::point::uniq(planes.to_vec());
        for i in &planes {
            if class(i) != Some(G::Plane) {
                return Err(value_error(format!(
                    "All objects should be Planes but got {}",
                    crate::order::class_name(i)
                )));
            }
        }
        if planes.len() < 2 {
            return Ok(false);
        }
        let first = &planes[0];
        let sol = self.plane_intersection(first, &GArg::Expr(planes[1].clone()))?;
        if sol.is_empty() {
            return Ok(false);
        }
        let line = sol[0].clone();
        for i in &planes[2..] {
            let l = self.plane_intersection(first, &GArg::Expr(i.clone()))?;
            if l.is_empty() || !self.linear_contains(&line, &GArg::Expr(l[0].clone()))? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn plane_distance(&self, p: &Expr, o: &GArg) -> Result<Expr> {
        if !self.plane_intersection(p, o)?.is_empty() {
            return Ok(self.zero());
        }
        let GArg::Expr(o) = o else {
            return Err(value_error("unsupported argument"));
        };
        if matches!(class(o), Some(G::Segment3D | G::Ray3D)) {
            let (a, b) = (&o.args()[0], &o.args()[1]);
            let line = self.linear3d_raw(G::Line3D, a, b)?;
            let inter = self.plane_intersection(p, &GArg::Expr(line))?;
            // A disjoint supporting line is parallel: every point on the
            // segment/ray has the same distance (SymPy #30779).
            let Some(pi) = inter.into_iter().next() else {
                return self.plane_distance(p, &GArg::Expr(a.clone()));
            };
            if self.linear_in(o, &pi)? {
                return self.plane_distance(p, &GArg::Expr(pi));
            }
            let seg = self.segment3d_new(&GArg::Expr(pi), &GArg::Expr(b.clone()))?;
            if self.entity_contains(&seg, &GArg::Expr(a.clone()))? == Some(true) {
                return self.plane_distance(p, &GArg::Expr(a.clone()));
            }
            return self.plane_distance(p, &GArg::Expr(b.clone()));
        }
        let a = if class(o) == Some(G::Point3D) {
            o.clone()
        } else {
            o.args()[0].clone()
        };
        let n = self.point_unit(&self.pt3(Self::plane_nv(p).to_vec())?)?;
        let d = self.pdot(&self.psub(&a, &p.args()[0])?, &n)?;
        self.gabs(&d)
    }
    fn plane_equals(&self, p: &Expr, o: &GArg) -> Result<bool> {
        let GArg::Expr(o) = o else {
            return Ok(false);
        };
        if class(o) != Some(G::Plane) {
            return Ok(false);
        }
        let x = self.symbol_with("x", &[(crate::assume::Fact::Real, true)])?;
        let y = self.symbol_with("y", &[(crate::assume::Fact::Real, true)])?;
        let z = self.symbol_with("z", &[(crate::assume::Fact::Real, true)])?;
        let a = self.plane_equation_xyz(p, &x, &y, &z)?;
        let b = self.plane_equation_xyz(o, &x, &y, &z)?;
        let q = self.cancel(&self.div(&a, &b)?, &[])?;
        Ok(self.is_constant_expr(&q)? == Some(true))
    }
    fn plane_intersection(&self, p: &Expr, o: &GArg) -> Result<Vec<Expr>> {
        let o = match o {
            GArg::Expr(e) if is_geom(e) => e.clone(),
            _ => self.to_point(o, Some(3))?,
        };
        let og = GArg::Expr(o.clone());
        if is_point(&o) {
            return Ok(if self.plane_contains(p, &og)? {
                vec![o]
            } else {
                vec![]
            });
        }
        if let Some(g) = class(&o).filter(|g| g.is_linear()) {
            let (p1, p2) = (&o.args()[0], &o.args()[1]);
            let kind = if g.is_segment() {
                G::Segment3D
            } else if g.is_ray() {
                G::Ray3D
            } else {
                G::Line3D
            };
            let o = self.linear_of_class(kind, p1, p2)?;
            let og = GArg::Expr(o.clone());
            if self.plane_contains(p, &og)? {
                return Ok(vec![o]);
            }
            let t = self.plain_dummy("plane_dummy");
            let a = self.pt3(self.linear_point_at(&o, &t)?.args().to_vec())?;
            let n = self.pt3(Self::plane_nv(p).to_vec())?;
            let eq = self.pdot(&self.psub(&a, &p.args()[0])?, &n)?;
            let c = self.vsolve_default(&eq, &t)?;
            if c.is_empty() {
                return Ok(vec![]);
            }
            let mut c: Vec<Expr> = c
                .into_iter()
                .filter(|i| crate::assume::facts(i).real() != Some(false))
                .collect();
            if c.len() > 1 {
                c.retain(|i| crate::assume::facts(i).real() == Some(true));
            }
            if c.len() != 1 {
                return Err(undecidable("not sure which point is real"));
            }
            let q = self.geom_subs(&a, &t, &c[0])?;
            if !self
                .entity_contains(&o, &GArg::Expr(q.clone()))?
                .unwrap_or(false)
            {
                return Ok(vec![]);
            }
            return Ok(vec![q]);
        }
        if class(&o) == Some(G::Plane) {
            if self.plane_equals(p, &og)? {
                return Ok(vec![p.clone()]);
            }
            if self.plane_is_parallel(p, &o)? == Some(true) {
                return Ok(vec![]);
            }
            let x = self.plain_dummy("x");
            let y = self.plain_dummy("y");
            let z = self.plain_dummy("z");
            let c = cross(self, Self::plane_nv(p), Self::plane_nv(&o))?;
            let d = self.plane_equation_xyz(p, &x, &y, &z)?;
            let e = self.plane_equation_xyz(&o, &x, &y, &z)?;
            let sol = self.linsolve_eqs(&[d, e], &[x.clone(), y.clone(), z.clone()])?;
            let Some(mut result) = sol else {
                return Ok(vec![]);
            };
            for s in [&x, &y, &z] {
                result = result
                    .iter()
                    .map(|r| self.gsubs(r, s, &self.zero()))
                    .collect::<Result<Vec<_>>>()?;
            }
            let pt = self.pt3(result)?;
            let line = self.line3d_new(
                &GArg::Expr(pt),
                &GArg::None,
                &GArg::Seq(c.into_iter().map(GArg::Expr).collect()),
            )?;
            return Ok(vec![line]);
        }
        Ok(vec![])
    }
    fn plane_is_coplanar(&self, p: &Expr, o: &Expr) -> Result<Option<bool>> {
        match class(o) {
            Some(G::Plane) => {
                let x = self.plain_dummy("plane_dummy");
                let y = self.plain_dummy("plane_dummy");
                let z = self.plain_dummy("plane_dummy");
                let a = self.plane_equation_xyz(p, &x, &y, &z)?;
                let b = self.plane_equation_xyz(o, &x, &y, &z)?;
                let q = self.cancel(&self.div(&a, &b)?, &[])?;
                let free = self.free_symbols(&q);
                Ok(Some(
                    !(free.contains(&x) || free.contains(&y) || free.contains(&z)),
                ))
            }
            Some(G::Point3D) => Ok(Some(self.plane_contains(p, &GArg::Expr(o.clone()))?)),
            Some(g) if g.is_a("LinearEntity3D") => {
                // SymPy's `all(i in self for i in self)`: iterating a Plane
                // raises.
                Err(Error::Type("'Plane' object is not iterable".into()))
            }
            Some(_) => Ok(Some(Self::plane_nv(p)[..2].iter().all(|c| c.is_zero()))),
            None => Ok(None),
        }
    }
    fn plane_is_parallel(&self, p: &Expr, l: &Expr) -> Result<Option<bool>> {
        match class(l) {
            Some(g) if g.is_a("LinearEntity3D") => {
                let a = self.linear_direction_ratio(l)?;
                let s = self.dot3(&a, Self::plane_nv(p))?;
                Ok(Some(s.is_zero()))
            }
            Some(G::Plane) => {
                let c = cross(self, Self::plane_nv(l), Self::plane_nv(p))?;
                Ok(Some(self.all_zero(&c)? == Some(true)))
            }
            _ => Ok(None),
        }
    }
    fn plane_is_perpendicular(&self, p: &Expr, l: &Expr) -> Result<bool> {
        match class(l) {
            Some(g) if g.is_a("LinearEntity3D") => {
                let a = self.linear_direction_ratio(l)?;
                let c = cross(self, &a, Self::plane_nv(p))?;
                Ok(self.all_zero(&c)? == Some(true))
            }
            Some(G::Plane) => Ok(self.dot3(Self::plane_nv(l), Self::plane_nv(p))?.is_zero()),
            _ => Ok(false),
        }
    }
    fn plane_parallel_plane(&self, p: &Expr, pt: &GArg) -> Result<Expr> {
        let kw = [("normal_vector".to_string(), GArg::Expr(p.args()[1].clone()))];
        self.plane_new(pt, &GArg::None, &GArg::None, &kw)
    }
    fn plane_perpendicular_line(&self, p: &Expr, pt: &GArg) -> Result<Expr> {
        self.line3d_new(pt, &GArg::None, &GArg::Expr(p.args()[1].clone()))
    }
    fn plane_perpendicular_plane(&self, p: &Expr, pts: &[GArg]) -> Result<Expr> {
        if pts.len() > 2 {
            return Err(value_error("No more than 2 pts should be provided."));
        }
        let mut pts = pts.to_vec();
        if pts.is_empty() {
            pts.push(GArg::Expr(p.args()[0].clone()));
        }
        let n = Self::plane_nv(p);
        let xy_zero = n[0].is_zero() && n[1].is_zero();
        if pts.len() == 1 {
            let dir = if xy_zero { [0, 1, 0] } else { [0, 0, 1] };
            let p0 = self.to_point(&pts[0], None)?;
            let d = self.pt3(dir.iter().map(|&i| self.integer(i)).collect())?;
            pts.push(GArg::Expr(self.padd(&p0, &d)?));
        }
        let p1 = self.to_point(&pts[0], Some(3))?;
        let p2 = self.to_point(&pts[1], Some(3))?;
        let l = self.line3d_new(
            &GArg::Expr(p1.clone()),
            &GArg::Expr(p2.clone()),
            &GArg::None,
        )?;
        let nl = self.line3d_new(
            &GArg::Expr(p1.clone()),
            &GArg::None,
            &GArg::Expr(p.args()[1].clone()),
        )?;
        let p3 = if self.linear_contains(&nl, &GArg::Expr(l.clone()))? {
            let mut p3 = if xy_zero {
                self.pt3(vec![self.zero(), self.one(), self.zero()])?
            } else {
                self.pt3(vec![self.zero(), self.zero(), self.one()])?
            };
            if self.linear_in(&l, &p3)? {
                p3 = self.point_mul(&p3, &self.integer(2))?;
            }
            p3
        } else {
            self.padd(&p1, &self.pt3(n.to_vec())?)?
        };
        self.plane_new(&GArg::Expr(p1), &GArg::Expr(p2), &GArg::Expr(p3), &[])
    }
    fn plane_projection_line(&self, p: &Expr, line: &Expr) -> Result<Expr> {
        let Some(g) = class(line).filter(|g| g.is_linear()) else {
            return Err(super::not_implemented("Enter a linear entity only"));
        };
        let a = self.plane_projection(p, &GArg::Expr(line.args()[0].clone()))?;
        let b = self.plane_projection(p, &GArg::Expr(line.args()[1].clone()))?;
        if a == b {
            return Ok(a);
        }
        let kind = if g.is_line() {
            G::Line3D
        } else if g.is_ray() {
            G::Ray3D
        } else {
            G::Segment3D
        };
        self.linear_of_class(kind, &a, &b)
    }
    fn plane_projection(&self, p: &Expr, pt: &GArg) -> Result<Expr> {
        let rv = self.to_point(pt, Some(3))?;
        if self.plane_contains(p, &GArg::Expr(rv.clone()))? {
            return Ok(rv);
        }
        let n = self.pt3(Self::plane_nv(p).to_vec())?;
        // Solve n·(rv - d*n - p1) = 0 directly. Constructing a line
        // introduces avoidable cancellation/solver tolerances for normals
        // with very differently scaled components (SymPy #28613).
        let d = self.div(
            &self.pdot(&self.psub(&rv, &p.args()[0])?, &n)?,
            &self.pdot(&n, &n)?,
        )?;
        self.psub(&rv, &self.point_mul(&n, &d)?)
    }
    fn plane_random_point(&self, p: &Expr, rng: &mut dyn GeomRng) -> Result<Expr> {
        let u = self.plain_dummy("plane_dummy");
        let v = self.plain_dummy("plane_dummy");
        let a = self.rational_from_f64(rng.gauss(0.0, 1.0))?;
        let b = self.rational_from_f64(rng.gauss(0.0, 1.0))?;
        let one = self.one();
        let two = self.integer(2);
        let a = self.sub(&self.mul([two.clone(), a])?, &one)?;
        let b = self.sub(&self.mul([two, b])?, &one)?;
        let ap = self.plane_arbitrary_point(p, &GArg::Expr(u.clone()), &GArg::Expr(v.clone()))?;
        self.subs_simultaneous(&ap, &[(u, a), (v, b)])
    }
    fn plane_parameter_value(
        &self,
        p: &Expr,
        other: &GArg,
        u: &GArg,
        v: &GArg,
    ) -> Result<crate::GVal> {
        use crate::GVal;
        let other = match other {
            GArg::Expr(e) if is_geom(e) => e.clone(),
            _ => self.to_point(other, Some(3))?,
        };
        if !is_point(&other) {
            return Err(value_error("other must be a point"));
        }
        if other == p.args()[0] {
            return Ok(GVal::Expr(other));
        }
        let is_sym = |a: &GArg| matches!(a, GArg::Expr(e) if matches!(e.node(), crate::expr::Node::Symbol(_)));
        let flags = bela_solvers::solve::SolveFlags {
            dict: true,
            ..Default::default()
        };
        let sols = if is_sym(u) && v.is_none() {
            let u = u.expr().expect("symbol").clone();
            let ap = self.plane_arbitrary_point(p, &GArg::Expr(u.clone()), &GArg::None)?;
            let delta = self.psub(&ap, &p.args()[0])?;
            let unit = self.point_unit(&self.psub(&other, &p.args()[0])?)?;
            let eq = self.psub(&delta, &unit)?;
            self.solve(eq.args().to_vec(), false, vec![u], true, flags)
        } else if is_sym(u) && is_sym(v) {
            let (uu, vv) = (
                u.expr().expect("symbol").clone(),
                v.expr().expect("symbol").clone(),
            );
            let ap = self.plane_arbitrary_point(p, u, v)?;
            let eq = self.psub(&ap, &other)?;
            self.solve(eq.args().to_vec(), false, vec![uu, vv], true, flags)
        } else {
            return Err(value_error("expecting 1 or 2 symbols"));
        };
        let sols = match sols.map_err(crate::unsolved)? {
            bela_solvers::solve::SolveOutput::Dicts(v) => v,
            _ => vec![],
        };
        if sols.is_empty() {
            return Err(value_error(format!(
                "Given point is not on {}",
                crate::order::class_name(p)
            )));
        }
        Ok(GVal::Dict(
            sols[0]
                .iter()
                .map(|(k, v)| (GVal::Expr(k.clone()), GVal::Expr(v.clone())))
                .collect(),
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PlaneContextInternal {
    /// `Plane(p1, normal_vector=normal)`.
    fn plane_normal(&self, p1: &Expr, normal: &[Expr]) -> Result<Expr>;
    fn plane_nv(p: &Expr) -> &[Expr];
    fn plane_equation_xyz(&self, p: &Expr, x: &Expr, y: &Expr, z: &Expr) -> Result<Expr>;
    /// `e.subs([(a, b), ...])`: one after the other.
    fn gsubs_seq(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr>;
    fn dot3(&self, a: &[Expr], b: &[Expr]) -> Result<Expr>;
    /// `e.is_constant()`.
    fn is_constant_expr(&self, e: &Expr) -> Result<Option<bool>>;
    /// `Matrix(v).is_zero_matrix`.
    fn all_zero(&self, v: &[Expr]) -> Result<Option<bool>>;
}

impl PlaneContextInternal for crate::Context {
    fn plane_normal(&self, p1: &Expr, normal: &[Expr]) -> Result<Expr> {
        let kw = [(
            "normal_vector".to_string(),
            GArg::Seq(normal.iter().cloned().map(GArg::Expr).collect()),
        )];
        self.plane_new(&GArg::Expr(p1.clone()), &GArg::None, &GArg::None, &kw)
    }
    fn plane_nv(p: &Expr) -> &[Expr] {
        p.args()[1].args()
    }
    fn plane_equation_xyz(&self, p: &Expr, x: &Expr, y: &Expr, z: &Expr) -> Result<Expr> {
        let a = self.pt3(vec![x.clone(), y.clone(), z.clone()])?;
        let b = self.point_direction_ratio(&p.args()[0], &a)?;
        let c = Self::plane_nv(p);
        let mut s = self.zero();
        for (i, j) in b.iter().zip(c) {
            s = self.add([s, self.mul([i.clone(), j.clone()])?])?;
        }
        Ok(s)
    }
    fn gsubs_seq(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let mut r = e.clone();
        for (a, b) in pairs {
            r = self.gsubs(&r, a, b)?;
        }
        Ok(r)
    }
    fn dot3(&self, a: &[Expr], b: &[Expr]) -> Result<Expr> {
        self.add(
            a.iter()
                .zip(b)
                .map(|(x, y)| self.mul([x.clone(), y.clone()]))
                .collect::<Result<Vec<_>>>()?,
        )
    }
    fn is_constant_expr(&self, e: &Expr) -> Result<Option<bool>> {
        Ok(Some(self.free_symbols(e).is_empty()))
    }
    fn all_zero(&self, v: &[Expr]) -> Result<Option<bool>> {
        let mut r = Some(true);
        for e in v {
            match crate::assume::facts(e).zero() {
                Some(true) => {}
                Some(false) => return Ok(Some(false)),
                None => r = None,
            }
        }
        Ok(r)
    }
}
