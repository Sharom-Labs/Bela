//! The properties and methods of the linear entities.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use super::super::{
    GArg, GeomClass, GeomRng, class, is_geom, is_point, not_implemented, type_error, undecidable,
};
use super::pts;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};

use GeomClass as G;

/// `Matrix(a).cross(Matrix(b))` of three components.
pub(crate) fn cross(c: &Context, a: &[Expr], b: &[Expr]) -> Result<Vec<Expr>> {
    let m = |i: usize, j: usize| -> Result<Expr> {
        c.sub(
            &c.mul([a[i].clone(), b[j].clone()])?,
            &c.mul([a[j].clone(), b[i].clone()])?,
        )
    };
    Ok(vec![m(1, 2)?, m(2, 0)?, m(0, 1)?])
}

/// Python's `str(float)`.
pub(crate) fn py_float(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e16 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LinearMethodsContext {
    /// `l.direction`: `p2 - p1`.
    fn linear_direction(&self, l: &Expr) -> Result<Expr>;
    /// `l.contains(other)`.
    fn linear_contains(&self, l: &Expr, other: &GArg) -> Result<bool>;
    /// `l.contains(other)`, and whether SymPy returns the answer as a SymPy
    /// Boolean (`S.true`, from `Segment2D`'s coordinate test) rather than a
    /// Python bool.
    fn linear_contains_sym(&self, l: &Expr, other: &GArg) -> Result<(bool, bool)>;
    /// `l.arbitrary_point(parameter)`.
    fn linear_arbitrary_point(&self, l: &Expr, parameter: &GArg) -> Result<Expr>;
    /// `l1.angle_between(l2)` (with `smallest`, `smallest_angle_between`).
    fn linear_angle_between(&self, l1: &Expr, l2: &Expr, smallest: bool) -> Result<Expr>;
    /// `l1.is_parallel(l2)`.
    fn linear_is_parallel(&self, l1: &Expr, l2: &Expr) -> Result<bool>;
    /// `l1.is_perpendicular(l2)`.
    fn linear_is_perpendicular(&self, l1: &Expr, l2: &Expr) -> Result<Option<bool>>;
    /// `l.is_similar(other)`.
    fn linear_is_similar(&self, l: &Expr, other: &GArg) -> Result<bool>;
    /// `l.length`.
    fn linear_length(&self, l: &Expr) -> Result<Expr>;
    /// `l.parallel_line(p)`.
    fn linear_parallel_line(&self, l: &Expr, p: &GArg) -> Result<Expr>;
    /// `l.perpendicular_line(p)`.
    fn linear_perpendicular_line(&self, l: &Expr, p: &GArg) -> Result<Expr>;
    /// `l.perpendicular_segment(p)`.
    fn linear_perpendicular_segment(&self, l: &Expr, p: &GArg) -> Result<Expr>;
    /// `l.distance(other)`.
    fn linear_distance(&self, l: &Expr, other: &GArg) -> Result<Expr>;
    /// `l.equals(other)`.
    fn linear_equals(&self, l: &Expr, other: &GArg) -> Result<bool>;
    /// `Segment.midpoint`.
    fn segment_midpoint(&self, l: &Expr) -> Result<Expr>;
    /// `Segment.perpendicular_bisector(p)`.
    fn segment_perpendicular_bisector(&self, l: &Expr, p: &GArg) -> Result<Expr>;
    /// `l.plot_interval(parameter)`.
    fn linear_plot_interval(&self, l: &Expr, parameter: &GArg) -> Result<Vec<Expr>>;
    /// `LinearEntity2D.bounds`.
    fn linear_bounds(&self, l: &Expr) -> Result<Vec<Expr>>;
    /// `LinearEntity2D.slope`.
    fn linear_slope(&self, l: &Expr) -> Result<Expr>;
    /// `Line2D.coefficients`.
    fn line_coefficients(&self, l: &Expr) -> Result<Vec<Expr>>;
    /// `Line2D.equation(x, y)`.
    fn line_equation(&self, l: &Expr, x: &GArg, y: &GArg) -> Result<Expr>;
    /// `Ray.xdirection` (`i` 0), `ydirection` (1) and `zdirection` (2).
    fn ray_direction_sign(&self, l: &Expr, i: usize) -> Result<Expr>;
    /// `r1.closing_angle(r2)`.
    fn ray_closing_angle(&self, r1: &Expr, r2: &Expr) -> Result<Expr>;
    /// `LinearEntity3D.direction_ratio`.
    fn linear_direction_ratio(&self, l: &Expr) -> Result<Vec<Expr>>;
    /// `LinearEntity3D.direction_cosine`.
    fn linear_direction_cosine(&self, l: &Expr) -> Result<Vec<Expr>>;
    /// `Line3D.equation(x, y, z, k)`.
    fn line3d_equation(&self, l: &Expr, names: [&GArg; 4]) -> Result<Expr>;
    /// `l.random_point(seed)`.
    fn linear_random_point(&self, l: &Expr, rng: &mut dyn GeomRng) -> Result<Expr>;
    /// `l1.bisectors(l2)`.
    fn linear_bisectors(&self, l1: &Expr, l2: &Expr) -> Result<Vec<Expr>>;
    /// The `_svg` path of a linear entity.
    fn linear_svg(&self, l: &Expr, scale_factor: f64, fill: &str) -> Result<String>;
}

impl LinearMethodsContext for crate::Context {
    fn linear_direction(&self, l: &Expr) -> Result<Expr> {
        let (p1, p2) = pts(l);
        self.psub(p2, p1)
    }
    fn linear_contains(&self, l: &Expr, other: &GArg) -> Result<bool> {
        Ok(self.linear_contains_sym(l, other)?.0)
    }
    fn linear_contains_sym(&self, l: &Expr, other: &GArg) -> Result<(bool, bool)> {
        let g = class(l).expect("linear");
        let other = self.entity_or_point(l, other)?;
        let (p1, p2) = pts(l);
        if g.is_line() {
            if is_point(&other) {
                return Ok((self.collinear(&[other, p1.clone(), p2.clone()])?, false));
            }
            if class(&other).is_some_and(GeomClass::is_linear) {
                let (q1, q2) = pts(&other);
                return Ok((
                    self.collinear(&[p1.clone(), p2.clone(), q1.clone(), q2.clone()])?,
                    false,
                ));
            }
            return Ok((false, false));
        }
        if g.is_ray() {
            if is_point(&other) {
                if self.collinear(&[p1.clone(), p2.clone(), other.clone()])? {
                    let d = self.psub(p2, p1)?;
                    let r = self.psub(&other, p1)?;
                    return Ok((self.g_is_ge(&self.pdot(&d, &r)?, &self.zero())?, false));
                }
                return Ok((false, false));
            }
            match class(&other) {
                Some(o) if o.is_ray() => {
                    let (q1, q2) = pts(&other);
                    if self.collinear(&[p1.clone(), p2.clone(), q1.clone(), q2.clone()])? {
                        let d = self.psub(p2, p1)?;
                        let e = self.psub(q2, q1)?;
                        return Ok((self.g_is_gt(&self.pdot(&d, &e)?, &self.zero())?, false));
                    }
                    return Ok((false, false));
                }
                Some(o) if o.is_segment() => {
                    let (q1, q2) = pts(&other);
                    return Ok((self.linear_in(l, q1)? && self.linear_in(l, q2)?, false));
                }
                _ => return Ok((false, false)),
            }
        }
        // Segment
        if is_point(&other) && self.collinear(&[other.clone(), p1.clone(), p2.clone()])? {
            {
                if g == G::Segment2D {
                    let slope = self.linear_slope(l)?;
                    let inv = self.div(&self.one(), &slope)?;
                    let vert = self.equals(&inv, &self.zero())?;
                    let (x, y) = (&other.args()[0], &other.args()[1]);
                    let test = |i: usize, c: &Expr| -> Result<Option<bool>> {
                        let a = self.sub(&p1.args()[i], c)?;
                        let b = self.sub(&p2.args()[i], c)?;
                        let isin = self.gle(&self.mul([a, b])?, &self.zero())?;
                        Ok(super::super::fuzzy(&isin))
                    };
                    if vert == Some(false)
                        && let Some(b) = test(0, x)?
                    {
                        return Ok((b, true));
                    }
                    if vert == Some(true)
                        && let Some(b) = test(1, y)?
                    {
                        return Ok((b, true));
                    }
                }
                let d1 = self.psub(&other, p1)?;
                let d2 = self.psub(&other, p2)?;
                let d = self.psub(p2, p1)?;
                let s = self.sub(
                    &self.add([self.point_abs(&d1)?, self.point_abs(&d2)?])?,
                    &self.point_abs(&d)?,
                )?;
                let eq = self.gsimp(&self.geq(&s, &self.zero())?)?;
                return match super::super::fuzzy(&eq) {
                    Some(b) => Ok((b, false)),
                    None => Err(undecidable(format!(
                        "Cannot determine if {} is in {}",
                        crate::display::to_str(&other),
                        crate::display::to_str(l)
                    ))),
                };
            }
        }
        if class(&other).is_some_and(GeomClass::is_segment) {
            let (q1, q2) = pts(&other);
            return Ok((self.linear_in(l, q1)? && self.linear_in(l, q2)?, false));
        }
        Ok((false, false))
    }
    fn linear_arbitrary_point(&self, l: &Expr, parameter: &GArg) -> Result<Expr> {
        let t = self.parameter_symbol(l, parameter, "t")?;
        self.linear_point_at(l, &t)
    }
    fn linear_angle_between(&self, l1: &Expr, l2: &Expr, smallest: bool) -> Result<Expr> {
        let lin = |e: &Expr| class(e).is_some_and(GeomClass::is_linear);
        if !lin(l1) || !lin(l2) {
            return Err(type_error("Must pass only LinearEntity objects"));
        }
        let v1 = self.linear_direction(l1)?;
        let v2 = self.linear_direction(l2)?;
        let mut dot = self.pdot(&v1, &v2)?;
        if smallest {
            dot = self.gabs(&dot)?;
        }
        let den = self.mul([self.point_abs(&v1)?, self.point_abs(&v2)?])?;
        self.func(Func::Acos, &[self.div(&dot, &den)?])
    }
    fn linear_is_parallel(&self, l1: &Expr, l2: &Expr) -> Result<bool> {
        let lin = |e: &Expr| class(e).is_some_and(GeomClass::is_linear);
        if !lin(l1) || !lin(l2) {
            return Err(type_error("Must pass only LinearEntity objects"));
        }
        let d2 = self.linear_direction(l2)?;
        self.point_is_scalar_multiple(&self.linear_direction(l1)?, &GArg::Expr(d2))
    }
    fn linear_is_perpendicular(&self, l1: &Expr, l2: &Expr) -> Result<Option<bool>> {
        let lin = |e: &Expr| class(e).is_some_and(GeomClass::is_linear);
        if !lin(l1) || !lin(l2) {
            return Err(type_error("Must pass only LinearEntity objects"));
        }
        let d = self.pdot(&self.linear_direction(l1)?, &self.linear_direction(l2)?)?;
        self.equals(&self.zero(), &d)
    }
    fn linear_is_similar(&self, l: &Expr, other: &GArg) -> Result<bool> {
        let (p1, p2) = pts(l);
        let line = self.line(p1, p2)?;
        self.linear_contains(&line, other)
    }
    fn linear_length(&self, l: &Expr) -> Result<Expr> {
        if class(l).is_some_and(GeomClass::is_segment) {
            let (p1, p2) = pts(l);
            return self.point_distance(p1, &GArg::Expr(p2.clone()));
        }
        Ok(self.ginf())
    }
    fn linear_parallel_line(&self, l: &Expr, p: &GArg) -> Result<Expr> {
        let p = self.to_point(p, Some(self.ambient_dimension(l)?))?;
        let q = self.padd(&p, &self.linear_direction(l)?)?;
        self.line(&p, &q)
    }
    fn linear_perpendicular_line(&self, l: &Expr, p: &GArg) -> Result<Expr> {
        let mut p = self.to_point(p, Some(self.ambient_dimension(l)?))?;
        if class(l).is_some_and(|g| g.is_a("LinearEntity2D")) {
            let q = self.padd(
                &p,
                &self.point_orthogonal_direction(&self.linear_direction(l)?)?,
            )?;
            return self.line(&p, &q);
        }
        if self.linear_in(l, &p)? {
            p = self.padd(
                &p,
                &self.point_orthogonal_direction(&self.linear_direction(l)?)?,
            )?;
        }
        let q = self.linear_projection_point(l, &p)?;
        self.line(&p, &q)
    }
    fn linear_perpendicular_segment(&self, l: &Expr, p: &GArg) -> Result<Expr> {
        let p = self.to_point(p, Some(self.ambient_dimension(l)?))?;
        if self.linear_in(l, &p)? {
            return Ok(p);
        }
        let perp = self.linear_perpendicular_line(l, &GArg::Expr(p.clone()))?;
        let (p1, p2) = pts(l);
        let line = self.line(p1, p2)?;
        let hit = self.geom_set_intersection(&line, &perp)?;
        let q = match self.finite_elements(&hit) {
            Some(v) if v.len() == 1 => v[0].clone(),
            _ => {
                return Err(super::super::value_error(
                    "not enough values to unpack (expected 1)",
                ));
            }
        };
        self.segment(&p, &q)
    }
    fn linear_distance(&self, l: &Expr, other: &GArg) -> Result<Expr> {
        let g = class(l).expect("linear");
        if g == G::Line3D {
            return self.line3d_distance(l, other);
        }
        let other = self.entity_or_point(l, other)?;
        let o = GArg::Expr(other.clone());
        if g.is_line() {
            if self.linear_contains(l, &o)? {
                return Ok(self.zero());
            }
            let s = self.linear_perpendicular_segment(l, &o)?;
            return self.entity_length(&s);
        }
        if g.is_ray() {
            if self.linear_contains(l, &o)? {
                return Ok(self.zero());
            }
            let (p1, p2) = pts(l);
            let proj = self.linear_projection(&self.line(p1, p2)?, &o)?;
            if self.linear_contains(l, &GArg::Expr(proj.clone()))? {
                return self.point_abs(&self.psub(&other, &proj)?);
            }
            return self.point_abs(&self.psub(&other, p1)?);
        }
        // Segment
        if is_point(&other) {
            let (p1, p2) = pts(l);
            let vp1 = self.psub(&other, p1)?;
            let vp2 = self.psub(&other, p2)?;
            let d = self.linear_direction(l)?;
            let s1 = self.gge(&self.pdot(&d, &vp1)?, &self.zero())?;
            let s2 = self.gle(&self.pdot(&d, &vp2)?, &self.zero())?;
            if self.gtruth(&s1)? {
                if self.gtruth(&s2)? {
                    return self.linear_distance(&self.line(p1, p2)?, &o);
                }
                return self.point_abs(&vp2);
            }
            if self.gtruth(&s2)? {
                return self.point_abs(&vp1);
            }
        }
        Err(not_implemented(""))
    }
    fn linear_equals(&self, l: &Expr, other: &GArg) -> Result<bool> {
        let g = class(l).expect("linear");
        let GArg::Expr(o) = other else {
            return Ok(false);
        };
        let og = class(o);
        let (p1, p2) = pts(l);
        if g.is_line() {
            if !og.is_some_and(GeomClass::is_line) {
                return Ok(false);
            }
            let (q1, q2) = pts(o);
            return self.collinear(&[p1.clone(), q1.clone(), p2.clone(), q2.clone()]);
        }
        if g.is_ray() {
            if !og.is_some_and(GeomClass::is_ray) {
                return Ok(false);
            }
            return Ok(p1 == &o.args()[0] && self.linear_in(l, &o.args()[1])?);
        }
        // isinstance(other, self.func)
        let same = match og {
            Some(c) => c == g || (g == G::Segment && c.is_segment()),
            None => false,
        };
        if !same {
            return Ok(false);
        }
        let mut a = l.args().to_vec();
        let mut b = o.args().to_vec();
        crate::order::ordered(&mut a);
        crate::order::ordered(&mut b);
        Ok(a == b)
    }
    fn segment_midpoint(&self, l: &Expr) -> Result<Expr> {
        let (p1, p2) = pts(l);
        self.point_midpoint(p1, &GArg::Expr(p2.clone()))
    }
    fn segment_perpendicular_bisector(&self, l: &Expr, p: &GArg) -> Result<Expr> {
        let mid = self.segment_midpoint(l)?;
        let line = self.linear_perpendicular_line(l, &GArg::Expr(mid.clone()))?;
        if !p.is_none() {
            let p2 = self.to_point(p, Some(self.ambient_dimension(l)?))?;
            if self.linear_in(&line, &p2)? {
                return self.segment(&p2, &mid);
            }
        }
        Ok(line)
    }
    fn linear_plot_interval(&self, l: &Expr, parameter: &GArg) -> Result<Vec<Expr>> {
        let t = self.real_symbol(parameter, "t")?;
        let g = class(l).expect("linear");
        let (a, b) = if g.is_line() {
            (-5, 5)
        } else if g.is_ray() {
            (0, 10)
        } else {
            (0, 1)
        };
        Ok(vec![t, self.integer(a), self.integer(b)])
    }
    fn linear_bounds(&self, l: &Expr) -> Result<Vec<Expr>> {
        let (p1, p2) = pts(l);
        let xs = [p1.args()[0].clone(), p2.args()[0].clone()];
        let ys = [p1.args()[1].clone(), p2.args()[1].clone()];
        Ok(vec![
            self.gmin(&xs)?,
            self.gmin(&ys)?,
            self.gmax(&xs)?,
            self.gmax(&ys)?,
        ])
    }
    fn linear_slope(&self, l: &Expr) -> Result<Expr> {
        let (p1, p2) = pts(l);
        let d = self.psub(p1, p2)?;
        let (d1, d2) = (&d.args()[0], &d.args()[1]);
        if d1.is_zero() {
            return Ok(self.ginf());
        }
        self.gsimp(&self.div(d2, d1)?)
    }
    fn line_coefficients(&self, l: &Expr) -> Result<Vec<Expr>> {
        let (p1, p2) = pts(l);
        let (x1, y1, x2, y2) = (&p1.args()[0], &p1.args()[1], &p2.args()[0], &p2.args()[1]);
        if x1 == x2 {
            return Ok(vec![self.one(), self.zero(), self.neg(x1)?]);
        }
        if y1 == y2 {
            return Ok(vec![self.zero(), self.one(), self.neg(y1)?]);
        }
        [
            self.sub(y1, y2)?,
            self.sub(x2, x1)?,
            self.sub(
                &self.mul([x1.clone(), y2.clone()])?,
                &self.mul([y1.clone(), x2.clone()])?,
            )?,
        ]
        .iter()
        .map(|e| self.gsimp(e))
        .collect()
    }
    fn line_equation(&self, l: &Expr, x: &GArg, y: &GArg) -> Result<Expr> {
        let x = self.real_symbol(x, "x")?;
        let y = self.real_symbol(y, "y")?;
        self.line_equation_xy(l, &x, &y)
    }
    fn ray_direction_sign(&self, l: &Expr, i: usize) -> Result<Expr> {
        let (p1, p2) = pts(l);
        let (a, b) = (&p1.args()[i], &p2.args()[i]);
        if self.g_is_lt(a, b)? {
            return Ok(self.ginf());
        }
        if a == b {
            return Ok(self.zero());
        }
        Ok(self.special(crate::expr::Special::NegativeInfinity))
    }
    fn ray_closing_angle(&self, r1: &Expr, r2: &Expr) -> Result<Expr> {
        if !(class(r1) == Some(G::Ray2D) && class(r2) == Some(G::Ray2D)) {
            return Err(type_error("Both arguments must be Ray2D objects."));
        }
        let angle = |r: &Expr| -> Result<Expr> {
            let d = self.linear_direction(r)?;
            self.func(Func::Atan2, &[d.args()[1].clone(), d.args()[0].clone()])
        };
        let mut a1 = angle(r1)?;
        let mut a2 = angle(r2)?;
        if self.g_is_lt(&self.mul([a1.clone(), a2.clone()])?, &self.zero())? {
            let two_pi = self.mul([self.integer(2), self.gpi()])?;
            if self.g_is_lt(&a1, &self.zero())? {
                a1 = self.add([two_pi.clone(), a1])?;
            }
            if self.g_is_lt(&a2, &self.zero())? {
                a2 = self.add([two_pi, a2])?;
            }
        }
        self.sub(&a1, &a2)
    }
    fn linear_direction_ratio(&self, l: &Expr) -> Result<Vec<Expr>> {
        let (p1, p2) = pts(l);
        self.point_direction_ratio(p1, p2)
    }
    fn linear_direction_cosine(&self, l: &Expr) -> Result<Vec<Expr>> {
        let (p1, p2) = pts(l);
        self.point_direction_cosine(p1, p2)
    }
    fn line3d_equation(&self, l: &Expr, names: [&GArg; 4]) -> Result<Expr> {
        let x = self.real_symbol(names[0], "x")?;
        let y = self.real_symbol(names[1], "y")?;
        let z = self.real_symbol(names[2], "z")?;
        let k = self.real_symbol(names[3], "k")?;
        let (p1, p2) = pts(l);
        let d = self.point_direction_ratio(p1, p2)?;
        let xyz = [x, y, z];
        let mut eqs = (0..3)
            .map(|i| {
                self.add([
                    self.mul([self.neg(&d[i])?, k.clone()])?,
                    xyz[i].clone(),
                    self.neg(&p1.args()[i])?,
                ])
            })
            .collect::<Result<Vec<_>>>()?;
        let mut kk = None;
        for i in 0..eqs.len() {
            if self.free_symbols(&eqs[i]).contains(&k)
                || crate::traverse::post_order(std::slice::from_ref(&eqs[i])).contains(&k)
            {
                // `solve(e, k)[0]` (no solution with an infinite ratio).
                let sols = self.vsolve_default(&eqs[i], &k)?;
                let Some(first) = sols.first() else {
                    return Err(Error::Index("list index out of range".into()));
                };
                kk = Some(first.clone());
                eqs.remove(i);
                break;
            }
        }
        // No equation has `k` when every direction ratio is nan.
        let Some(kk) = kk else {
            return Err(Error::UnboundLocal(
                "cannot access local variable 'kk' where it is not associated with a value".into(),
            ));
        };
        let out = eqs
            .iter()
            .map(|e| Ok(self.numer_denom(&self.gsubs(e, &k, &kk)?)?.0))
            .collect::<Result<Vec<_>>>()?;
        self.tuple(&out)
    }
    fn linear_random_point(&self, l: &Expr, rng: &mut dyn GeomRng) -> Result<Expr> {
        let g = class(l).expect("linear");
        let t = self.plain_dummy("line_dummy");
        let pt = self.linear_point_at(l, &t)?;
        let v = if g.is_ray() {
            rng.gauss(0.0, 1.0).abs()
        } else if g.is_segment() {
            rng.random()
        } else {
            rng.gauss(0.0, 1.0)
        };
        let v = self.rational_from_f64(v)?;
        self.geom_subs(&pt, &t, &v)
    }
    fn linear_bisectors(&self, l1: &Expr, l2: &Expr) -> Result<Vec<Expr>> {
        if !class(l2).is_some_and(GeomClass::is_linear) {
            return Err(super::super::geometry_error(format!(
                "Expecting LinearEntity, not {}",
                crate::display::to_str(l2)
            )));
        }
        let (mut a, mut b) = (l1.clone(), l2.clone());
        if self.ambient_dimension(&a.args()[0])? != self.ambient_dimension(&b.args()[0])? {
            if class(&a) == Some(G::Line2D) {
                std::mem::swap(&mut a, &mut b);
            }
            let ignore = Some(super::super::point::OnMorph::Ignore);
            let v1 = self.normalize_dimension(
                &[a.args()[0].clone(), b.args()[0].clone()],
                None,
                ignore.clone(),
            )?;
            let v2 = self.normalize_dimension(
                &[a.args()[1].clone(), b.args()[1].clone()],
                None,
                ignore,
            )?;
            b = self.line(&v1[1], &v2[1])?;
        }
        let point =
            self.geom_intersection(&[GArg::Expr(a.clone()), GArg::Expr(b.clone())], false)?;
        if point.is_empty() {
            return Err(super::super::geometry_error("The lines do not intersect"));
        }
        let pt = point[0].clone();
        if class(&pt).is_some_and(GeomClass::is_line) {
            return Ok(vec![l1.clone()]);
        }
        let d1 = self.point_unit(&self.linear_direction(&a)?)?;
        let d2 = self.point_unit(&self.linear_direction(&b)?)?;
        let s = self.padd(&self.padd(&pt, &d1)?, &d2)?;
        let dd = self.psub(&self.padd(&pt, &d1)?, &d2)?;
        Ok(vec![self.line(&pt, &s)?, self.line(&pt, &dd)?])
    }
    fn linear_svg(&self, l: &Expr, scale_factor: f64, fill: &str) -> Result<String> {
        let g = class(l).expect("linear");
        let (p1, p2) = pts(l);
        let n1 = self.point_evalf(p1, 15)?;
        let n2 = self.point_evalf(p2, 15)?;
        let c = |p: &Expr| {
            format!(
                "{},{}",
                crate::display::to_str(&p.args()[0]),
                crate::display::to_str(&p.args()[1])
            )
        };
        let path = format!("M {} L {}", c(&n1), c(&n2));
        let markers = if g.is_line() {
            " marker-start=\"url(#markerReverseArrow)\" marker-end=\"url(#markerArrow)\""
        } else if g.is_ray() {
            " marker-start=\"url(#markerCircle)\" marker-end=\"url(#markerArrow)\""
        } else {
            " "
        };
        Ok(format!(
            "<path fill-rule=\"evenodd\" fill=\"{fill}\" stroke=\"#555555\" stroke-width=\"{}\" opacity=\"0.6\" d=\"{path}\"{markers}/>",
            py_float(2.0 * scale_factor)
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LinearMethodsContextInternal {
    /// `Point(other, dim=self.ambient_dimension)` unless `other` is an
    /// entity.
    fn entity_or_point(&self, l: &Expr, other: &GArg) -> Result<Expr>;
    /// `l._span_test(other)`.
    fn span_test(&self, l: &Expr, other: &Expr) -> Result<i64>;
    /// `p in l` (`LinearEntity.__contains__`).
    fn linear_in(&self, l: &Expr, p: &Expr) -> Result<bool>;
    /// `p1 + (p2 - p1)*t`.
    fn linear_point_at(&self, l: &Expr, t: &Expr) -> Result<Expr>;
    /// The elements of a `FiniteSet` (`None` if `s` is not one).
    fn finite_elements(&self, s: &Expr) -> Option<Vec<Expr>>;
    /// `Line3D.distance(other)`.
    fn line3d_distance(&self, l: &Expr, other: &GArg) -> Result<Expr>;
    /// `Line2D.equation` in the symbols `x` and `y`.
    fn line_equation_xy(&self, l: &Expr, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `solve(e, x)` as a list.
    fn vsolve_default(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `Rational(v)` of a float (exact).
    fn rational_from_f64(&self, v: f64) -> Result<Expr>;
}

impl LinearMethodsContextInternal for crate::Context {
    fn entity_or_point(&self, l: &Expr, other: &GArg) -> Result<Expr> {
        match other {
            GArg::Expr(e) if is_geom(e) => Ok(e.clone()),
            _ => self.to_point(other, Some(self.ambient_dimension(l)?)),
        }
    }
    fn span_test(&self, l: &Expr, other: &Expr) -> Result<i64> {
        let (p1, _) = pts(l);
        if p1 == other {
            return Ok(0);
        }
        let rel = self.psub(other, p1)?;
        let d = self.linear_direction(l)?;
        if self.g_is_gt(&self.pdot(&d, &rel)?, &self.zero())? {
            return Ok(1);
        }
        Ok(-1)
    }
    fn linear_in(&self, l: &Expr, p: &Expr) -> Result<bool> {
        self.linear_contains(l, &GArg::Expr(p.clone()))
    }
    fn linear_point_at(&self, l: &Expr, t: &Expr) -> Result<Expr> {
        let (p1, p2) = pts(l);
        let d = self.psub(p2, p1)?;
        self.padd(p1, &self.point_mul(&d, t)?)
    }
    fn finite_elements(&self, s: &Expr) -> Option<Vec<Expr>> {
        match s.node() {
            Node::Compound(crate::expr::Compound::FiniteSet, a) => Some(a.to_vec()),
            Node::Compound(crate::expr::Compound::EmptySet, _) => Some(vec![]),
            _ => None,
        }
    }
    fn line3d_distance(&self, l: &Expr, other: &GArg) -> Result<Expr> {
        let other = match other {
            GArg::Seq(_) | GArg::List(_) => match self.to_point(other, Some(3)) {
                Ok(p) => GArg::Expr(p),
                Err(Error::InvalidArgument(_)) => other.clone(),
                Err(e) => return Err(e),
            },
            _ => other.clone(),
        };
        let o = match &other {
            GArg::Expr(e) => e.clone(),
            _ => {
                return Err(not_implemented(format!(
                    "{} has type {}, which is unsupported",
                    super::super::point::arg_str(&other),
                    other.type_name()
                )));
            }
        };
        match class(&o) {
            Some(G::Point3D) => {
                if self.linear_contains(l, &other)? {
                    return Ok(self.zero());
                }
                let s = self.linear_perpendicular_segment(l, &other)?;
                self.entity_length(&s)
            }
            Some(G::Line3D) => {
                if *l == o {
                    return Ok(self.zero());
                }
                if self.linear_is_parallel(l, &o)? {
                    let q1 = GArg::Expr(o.args()[0].clone());
                    if self.linear_contains(l, &q1)? {
                        return Ok(self.zero());
                    }
                    let s = self.linear_perpendicular_segment(l, &q1)?;
                    return self.entity_length(&s);
                }
                let a = self.linear_direction_ratio(l)?;
                let b = self.linear_direction_ratio(&o)?;
                let normal = cross(self, &a, &b)?;
                let plane = self.plane_normal(&l.args()[0], &normal)?;
                self.point_distance(&o.args()[0], &GArg::Expr(plane))
            }
            Some(G::Plane) => self.plane_distance(&o, &GArg::Expr(l.clone())),
            _ => Err(not_implemented(format!(
                "{} has type <class '{}'>, which is unsupported",
                crate::display::to_str(&o),
                crate::order::class_name(&o)
            ))),
        }
    }
    fn line_equation_xy(&self, l: &Expr, x: &Expr, y: &Expr) -> Result<Expr> {
        let (p1, p2) = pts(l);
        if p1.args()[0] == p2.args()[0] {
            return self.sub(x, &p1.args()[0]);
        }
        if p1.args()[1] == p2.args()[1] {
            return self.sub(y, &p1.args()[1]);
        }
        let c = self.line_coefficients(l)?;
        self.add([
            self.mul([c[0].clone(), x.clone()])?,
            self.mul([c[1].clone(), y.clone()])?,
            c[2].clone(),
        ])
    }
    fn vsolve_default(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let solved = self.solve(
            vec![e.clone()],
            true,
            vec![x.clone()],
            false,
            Default::default(),
        );
        match solved.map_err(crate::unsolved)? {
            bela_solvers::solve::SolveOutput::Exprs(v) => Ok(v),
            bela_solvers::solve::SolveOutput::Dicts(v) => Ok(v
                .iter()
                .map(|d| bela_solvers::solve::sol_get(d, x))
                .collect()),
            _ => Ok(vec![]),
        }
    }
    fn rational_from_f64(&self, v: f64) -> Result<Expr> {
        let r = num_rational::BigRational::from_float(v)
            .ok_or_else(|| super::super::value_error("cannot convert float to Rational"))?;
        Ok(self.number_rat(r))
    }
}
