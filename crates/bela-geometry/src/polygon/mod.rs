//! `Polygon(*vertices)` (`sympy/geometry/polygon.py`), with
//! `RegularPolygon` ([`regular`]) and `Triangle` ([`triangle`]); the
//! distance between convex polygons is in [`distance`].
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

pub mod distance;
pub mod regular;
pub mod triangle;

use super::point::PointKw;
use super::{GArg, GeomClass, Kw, class, is_point, kwarg, value_error};
use crate::error::Result;
use crate::expr::{Expr, Func};
use bela_solvers::solve::SolveFlags;
use bela_solvers::solve::SolveOutput;
use bela_solvers::solve::sol_get;

use GeomClass as G;

/// A Python index (negative from the end) into a list of length `n`.
pub(crate) fn py_idx(i: i64, n: usize) -> usize {
    if i < 0 {
        (n as i64 + i) as usize
    } else {
        i as usize
    }
}

/// The `PointKw` of the keywords given to `Polygon` (passed to `Point`).
pub(crate) fn point_kw(kw: &Kw) -> PointKw {
    PointKw {
        evaluate: kwarg(kw, "evaluate").map(GArg::truthy),
        dim: Some(2),
        ..PointKw::default()
    }
}

/// `rotate_left(s, least_rotation(s))`.
fn least_rotation_of(s: &[usize]) -> Vec<usize> {
    let k = least_rotation(s);
    let mut v = s.to_vec();
    v.rotate_left(k);
    v
}

/// SymPy's `least_rotation(x)` (Booth's algorithm), with Python's
/// negative indexing.
fn least_rotation(x: &[usize]) -> usize {
    let s: Vec<usize> = x.iter().chain(x.iter()).cloned().collect();
    let len = s.len() as i64;
    let at = |i: i64| -> usize {
        if i < 0 {
            (len + i) as usize
        } else {
            i as usize
        }
    };
    let mut f: Vec<i64> = vec![-1; s.len()];
    let mut k: i64 = 0;
    for j in 1..len {
        let sj = s[j as usize];
        let mut i = f[at(j - k - 1)];
        while i != -1 && sj != s[at(k + i + 1)] {
            if sj < s[at(k + i + 1)] {
                k = j - i - 1;
            }
            i = f[at(i)];
        }
        if sj != s[at(k + i + 1)] {
            if sj < s[at(k)] {
                k = j;
            }
            f[at(j - k)] = -1;
        } else {
            f[at(j - k)] = i + 1;
        }
    }
    k as usize
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolygonContext {
    /// `Polygon(*args, n=0, **kwargs)`.
    fn polygon_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr>;
    /// `p.vertices`.
    fn polygon_vertices(&self, p: &Expr) -> Result<Vec<Expr>>;
    /// `p.area`.
    fn polygon_area(&self, p: &Expr) -> Result<Expr>;
    /// `p.angles`: `{vertex: angle}` in order.
    fn polygon_angles(&self, p: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `p.perimeter`.
    fn polygon_perimeter(&self, p: &Expr) -> Result<Expr>;
    /// `p.centroid`.
    fn polygon_centroid(&self, p: &Expr) -> Result<Expr>;
    /// `p.second_moment_of_area(point)`.
    fn polygon_second_moment_of_area(&self, p: &Expr, point: Option<&Expr>) -> Result<Vec<Expr>>;
    /// `p.first_moment_of_area(point)`.
    fn polygon_first_moment_of_area(&self, p: &Expr, point: &GArg) -> Result<Vec<Expr>>;
    /// `p.section_modulus(point)`.
    fn polygon_section_modulus(&self, p: &Expr, point: &GArg) -> Result<Vec<Expr>>;
    /// `p.sides`.
    fn polygon_sides(&self, p: &Expr) -> Result<Vec<Expr>>;
    /// `p.bounds`.
    fn polygon_bounds(&self, p: &Expr) -> Result<Vec<Expr>>;
    /// `p.is_convex()`.
    fn polygon_is_convex(&self, p: &Expr) -> Result<bool>;
    /// `p.encloses_point(q)`.
    fn polygon_encloses_point(&self, p: &Expr, q: &GArg) -> Result<Option<bool>>;
    /// `p.arbitrary_point(parameter)`.
    fn polygon_arbitrary_point(&self, p: &Expr, parameter: &GArg) -> Result<Expr>;
    /// `p.parameter_value(other, t)`.
    fn polygon_parameter_value(
        &self,
        p: &Expr,
        other: &GArg,
        t: &Expr,
    ) -> Result<Vec<(Expr, Expr)>>;
    /// `p.intersection(o)`.
    fn polygon_intersection(&self, p: &Expr, o: &GArg) -> Result<Vec<Expr>>;
    /// `p.cut_section(line)`: the parts above and below.
    fn polygon_cut_section(&self, p: &Expr, line: &Expr) -> Result<(Option<Expr>, Option<Expr>)>;
    /// `o in p` (`Polygon.__contains__`).
    fn polygon_contains(&self, p: &Expr, o: &Expr) -> Result<bool>;
    /// `Polygon._hashable_content()`: the vertices rotated and reflected
    /// to a canonical order, as equality compares them.
    fn polygon_canonical(&self, p: &Expr) -> Vec<Expr>;
    /// `p == q` for polygons (`Basic.__eq__` with the canonical content).
    fn polygon_eq(&self, p: &Expr, q: &Expr) -> Result<bool>;
    /// `p.bisectors(prec)` (`Polygon.bisectors`): `{vertex: Ray}`.
    fn polygon_bisectors(&self, p: &Expr, prec: Option<i64>) -> Result<Vec<(Expr, Expr)>>;
    /// The `_svg` path of a polygon.
    fn polygon_svg(&self, p: &Expr, scale_factor: f64, fill: &str) -> Result<String>;
    /// `rad(d)`: `d*pi/180`.
    fn geom_rad(&self, d: &Expr) -> Result<Expr>;
    /// `deg(r)`: `r/pi*180`.
    fn geom_deg(&self, r: &Expr) -> Result<Expr>;
}

impl PolygonContext for crate::Context {
    fn polygon_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr> {
        let n = kwarg(kw, "n").cloned().unwrap_or(GArg::None);
        let rest: Vec<(String, GArg)> = kw.iter().filter(|(k, _)| k != "n").cloned().collect();
        if n.truthy() {
            let mut a = args.to_vec();
            if a.len() == 2 {
                a.push(n);
            } else if a.len() == 3 {
                a.insert(2, n);
            }
            return self.regular_polygon_new(&a, &rest);
        }
        let pkw = point_kw(&rest);
        let vertices = args
            .iter()
            .map(|a| self.gpoint_new(std::slice::from_ref(a), &pkw))
            .collect::<Result<Vec<_>>>()?;
        let mut nodup: Vec<Expr> = vec![];
        for p in vertices {
            if nodup.last() == Some(&p) {
                continue;
            }
            nodup.push(p);
        }
        if nodup.len() > 1 && nodup.last() == nodup.first() {
            nodup.pop();
        }
        // Dropping middle points one by one can drop an end of the segment
        // when the points do not come in the order of their line.
        if nodup.len() > 2
            && let Some((a, c)) = self.collinear_extremes(&nodup)?
        {
            nodup = vec![a, c];
        }
        let mut i: i64 = -3;
        while i < nodup.len() as i64 - 3 && nodup.len() > 2 {
            let n = nodup.len();
            let a = nodup[py_idx(i, n)].clone();
            let b = nodup[py_idx(i + 1, n)].clone();
            let c = nodup[py_idx(i + 2, n)].clone();
            if self.collinear(&[a.clone(), b, c.clone()])? {
                nodup.remove(py_idx(i + 1, n));
                if a == c {
                    let n = nodup.len();
                    nodup.remove(py_idx(i, n));
                }
            } else {
                i += 1;
            }
        }
        self.polygon_of(nodup, &rest)
    }
    fn polygon_vertices(&self, p: &Expr) -> Result<Vec<Expr>> {
        if class(p) == Some(G::RegularPolygon) {
            return self.regular_vertices(p);
        }
        Ok(p.args().to_vec())
    }
    fn polygon_area(&self, p: &Expr) -> Result<Expr> {
        if class(p) == Some(G::RegularPolygon) {
            return self.regular_area(p);
        }
        let args = p.args();
        let n = args.len();
        let mut terms = vec![];
        for i in 0..n {
            let a = &args[(i + n - 1) % n];
            let b = &args[i];
            terms.push(self.sub(
                &self.mul([a.args()[0].clone(), b.args()[1].clone()])?,
                &self.mul([b.args()[0].clone(), a.args()[1].clone()])?,
            )?);
        }
        let area = self.add(terms)?;
        self.div(&self.gsimp(&area)?, &self.integer(2))
    }
    fn polygon_angles(&self, p: &Expr) -> Result<Vec<(Expr, Expr)>> {
        if class(p) == Some(G::RegularPolygon) {
            let ang = self.regular_interior_angle(p)?;
            return Ok(self
                .polygon_vertices(p)?
                .into_iter()
                .map(|v| (v, ang.clone()))
                .collect());
        }
        let args = self.polygon_vertices(p)?;
        let n = args.len();
        let mut ret: Vec<(Expr, Expr)> = vec![];
        let two_pi = self.mul([self.integer(2), self.gpi()])?;
        for i in 0..n {
            let a = &args[(i + 2 * n - 2) % n];
            let b = &args[(i + n - 1) % n];
            let c = &args[i];
            let reflex = self.linear_angle_between(&self.ray(b, a)?, &self.ray(b, c)?, false)?;
            let ang = if self.is_clockwise(a, b, c)? {
                self.sub(&two_pi, &reflex)?
            } else {
                reflex
            };
            match ret.iter_mut().find(|(k, _)| k == b) {
                Some(e) => e.1 = ang,
                None => ret.push((b.clone(), ang)),
            }
        }
        let sum = self.add(ret.iter().map(|(_, v)| v.clone()))?;
        let w = self.sub(
            &self.div(
                &self.sub(&self.div(&sum, &self.gpi())?, &self.one())?,
                &self.integer(n as i64 - 2),
            )?,
            &self.one(),
        )?;
        match crate::assume::facts(&w).positive() {
            Some(true) => {
                for (_, v) in ret.iter_mut() {
                    *v = self.sub(&two_pi, v)?;
                }
            }
            Some(false) => {}
            None => return Err(value_error("could not determine Polygon orientation.")),
        }
        Ok(ret)
    }
    fn polygon_perimeter(&self, p: &Expr) -> Result<Expr> {
        let args = self.polygon_vertices(p)?;
        let n = args.len();
        let mut terms = vec![];
        for i in 0..n {
            terms.push(self.point_distance(&args[(i + n - 1) % n], &GArg::Expr(args[i].clone()))?);
        }
        self.gsimp(&self.add(terms)?)
    }
    fn polygon_centroid(&self, p: &Expr) -> Result<Expr> {
        if class(p) == Some(G::RegularPolygon) {
            return Ok(p.args()[0].clone());
        }
        let area = self.polygon_area(p)?;
        if area.is_zero() {
            return Err(super::geometry_error(
                "Centroid is undefined for a polygon with zero area.",
            ));
        }
        let a = self.div(&self.one(), &self.mul([self.integer(6), area])?)?;
        let args = p.args();
        let n = args.len();
        let (mut cx, mut cy) = (vec![], vec![]);
        for i in 0..n {
            let (x1, y1) = (
                &args[(i + n - 1) % n].args()[0],
                &args[(i + n - 1) % n].args()[1],
            );
            let (x2, y2) = (&args[i].args()[0], &args[i].args()[1]);
            let v = self.sub(
                &self.mul([x1.clone(), y2.clone()])?,
                &self.mul([x2.clone(), y1.clone()])?,
            )?;
            cx.push(self.mul([v.clone(), self.add([x1.clone(), x2.clone()])?])?);
            cy.push(self.mul([v, self.add([y1.clone(), y2.clone()])?])?);
        }
        let cx = self.gsimp(&self.mul([a.clone(), self.add(cx)?])?)?;
        let cy = self.gsimp(&self.mul([a, self.add(cy)?])?)?;
        self.pt(vec![cx, cy])
    }
    fn polygon_second_moment_of_area(&self, p: &Expr, point: Option<&Expr>) -> Result<Vec<Expr>> {
        let args = self.polygon_vertices(p)?;
        let n = args.len();
        let two = self.integer(2);
        let sq = |e: &Expr| self.pow(e, &two);
        let (mut ixx, mut iyy, mut ixy) = (vec![], vec![], vec![]);
        for i in 0..n {
            let (x1, y1) = (
                &args[(i + n - 1) % n].args()[0],
                &args[(i + n - 1) % n].args()[1],
            );
            let (x2, y2) = (&args[i].args()[0], &args[i].args()[1]);
            let v = self.sub(
                &self.mul([x1.clone(), y2.clone()])?,
                &self.mul([x2.clone(), y1.clone()])?,
            )?;
            ixx.push(self.mul([
                self.add([sq(y1)?, self.mul([y1.clone(), y2.clone()])?, sq(y2)?])?,
                v.clone(),
            ])?);
            iyy.push(self.mul([
                self.add([sq(x1)?, self.mul([x1.clone(), x2.clone()])?, sq(x2)?])?,
                v.clone(),
            ])?);
            ixy.push(self.mul([
                self.add([
                    self.mul([x1.clone(), y2.clone()])?,
                    self.mul([self.mul([two.clone(), x1.clone()])?, y1.clone()])?,
                    self.mul([self.mul([two.clone(), x2.clone()])?, y2.clone()])?,
                    self.mul([x2.clone(), y1.clone()])?,
                ])?,
                v,
            ])?);
        }
        let (ixx, iyy, ixy) = (self.add(ixx)?, self.add(iyy)?, self.add(ixy)?);
        let a = self.polygon_area(p)?;
        let c = self.polygon_centroid(p)?;
        let (cx, cy) = (c.args()[0].clone(), c.args()[1].clone());
        let ixx_c = self.sub(
            &self.div(&ixx, &self.integer(12))?,
            &self.mul([a.clone(), sq(&cy)?])?,
        )?;
        let iyy_c = self.sub(
            &self.div(&iyy, &self.integer(12))?,
            &self.mul([a.clone(), sq(&cx)?])?,
        )?;
        let ixy_c = self.sub(
            &self.div(&ixy, &self.integer(24))?,
            &self.mul([a.clone(), self.mul([cx.clone(), cy.clone()])?])?,
        )?;
        // Corners in clockwise order give the area and the moments a
        // negative sign, which isn't a property of the figure.
        let clockwise = crate::assume::facts(&a).negative() == Some(true);
        let oriented = |moments: Vec<Expr>| -> Result<Vec<Expr>> {
            if clockwise {
                moments.iter().map(|m| self.neg(m)).collect()
            } else {
                Ok(moments)
            }
        };
        let Some(pt) = point else {
            return oriented(vec![ixx_c, iyy_c, ixy_c]);
        };
        let dx = self.sub(&pt.args()[0], &cx)?;
        let dy = self.sub(&pt.args()[1], &cy)?;
        oriented(vec![
            self.add([ixx_c, self.mul([a.clone(), sq(&dy)?])?])?,
            self.add([iyy_c, self.mul([a.clone(), sq(&dx)?])?])?,
            self.add([ixy_c, self.mul([a, self.mul([dx, dy])?])?])?,
        ])
    }
    fn polygon_first_moment_of_area(&self, p: &Expr, point: &GArg) -> Result<Vec<Expr>> {
        let (point, xc, yc) = if point.truthy() {
            let c = self.polygon_centroid(p)?;
            let pt = self.to_point(point, None)?;
            (pt, c.args()[0].clone(), c.args()[1].clone())
        } else {
            let c = self.polygon_centroid(p)?;
            (c.clone(), c.args()[0].clone(), c.args()[1].clone())
        };
        let h_line = self.line_slope(&point, &self.zero())?;
        let v_line = self.line_slope(&point, &self.ginf())?;
        let h = self.polygon_cut_section(p, &h_line)?;
        let v = self.polygon_cut_section(p, &v_line)?;
        let smaller = |pair: &(Option<Expr>, Option<Expr>)| -> Result<Expr> {
            let none =
                || crate::Error::Attribute("'NoneType' object has no attribute 'area'".into());
            let a = pair.0.clone().ok_or_else(none)?;
            let area_a = self.polygon_area(&a)?;
            let b = pair.1.clone().ok_or_else(none)?;
            if self.g_is_le(&area_a, &self.polygon_area(&b)?)? {
                Ok(a)
            } else {
                Ok(b)
            }
        };
        let p1 = smaller(&h)?;
        let p2 = smaller(&v)?;
        let qx = self.mul([
            self.sub(&self.polygon_centroid(&p1)?.args()[1], &yc)?,
            self.polygon_area(&p1)?,
        ])?;
        let qy = self.mul([
            self.sub(&self.polygon_centroid(&p2)?.args()[0], &xc)?,
            self.polygon_area(&p2)?,
        ])?;
        Ok(vec![qx, qy])
    }
    fn polygon_section_modulus(&self, p: &Expr, point: &GArg) -> Result<Vec<Expr>> {
        let c = self.polygon_centroid(p)?;
        let (xc, yc) = (&c.args()[0], &c.args()[1]);
        let (x, y) = if point.is_none() {
            let b = self.polygon_bounds(p)?;
            (
                self.gmax(&[self.sub(xc, &b[0])?, self.sub(&b[2], xc)?])?,
                self.gmax(&[self.sub(yc, &b[1])?, self.sub(&b[3], yc)?])?,
            )
        } else {
            let pt = self.to_point(point, None)?;
            (self.sub(&pt.args()[0], xc)?, self.sub(&pt.args()[1], yc)?)
        };
        let sm = self.polygon_second_moment_of_area(p, None)?;
        Ok(vec![self.div(&sm[0], &y)?, self.div(&sm[1], &x)?])
    }
    fn polygon_sides(&self, p: &Expr) -> Result<Vec<Expr>> {
        let v = self.polygon_vertices(p)?;
        let n = v.len();
        (0..n)
            .map(|i| self.segment(&v[i], &v[(i + 1) % n]))
            .collect()
    }
    fn polygon_bounds(&self, p: &Expr) -> Result<Vec<Expr>> {
        let v = self.polygon_vertices(p)?;
        let xs: Vec<Expr> = v.iter().map(|p| p.args()[0].clone()).collect();
        let ys: Vec<Expr> = v.iter().map(|p| p.args()[1].clone()).collect();
        Ok(vec![
            self.gmin(&xs)?,
            self.gmin(&ys)?,
            self.gmax(&xs)?,
            self.gmax(&ys)?,
        ])
    }
    fn polygon_is_convex(&self, p: &Expr) -> Result<bool> {
        let args = self.polygon_vertices(p)?;
        let n = args.len();
        let cw = self.is_clockwise(&args[n - 2], &args[n - 1], &args[0])?;
        for i in 1..n {
            let a = &args[(i + n - 2) % n];
            let b = &args[(i + n - 1) % n];
            if cw ^ self.is_clockwise(a, b, &args[i])? {
                return Ok(false);
            }
        }
        let sides = self.polygon_sides(p)?;
        for (i, si) in sides.iter().enumerate() {
            let pts = si.args();
            let start = if i == sides.len() - 1 { 1 } else { 0 };
            for sj in sides.iter().take(i.saturating_sub(1)).skip(start) {
                if !pts.contains(&sj.args()[0]) && !pts.contains(&sj.args()[1]) {
                    let hit = self.entity_intersection(si, &GArg::Expr(sj.clone()))?;
                    if !hit.is_empty() {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }
    fn polygon_encloses_point(&self, p: &Expr, q: &GArg) -> Result<Option<bool>> {
        if class(p) == Some(G::RegularPolygon) {
            return self.regular_encloses_point(p, q);
        }
        let q = self.to_point(q, Some(2))?;
        let verts = self.polygon_vertices(p)?;
        if verts.contains(&q) {
            return Ok(Some(false));
        }
        for s in self.polygon_sides(p)? {
            if self.linear_in(&s, &q)? {
                return Ok(Some(false));
            }
        }
        let mut lit = vec![];
        for v in &verts {
            let d = self.psub(v, &q)?;
            if !self.free_symbols(&d).is_empty() {
                return Ok(None);
            }
            lit.push(d);
        }
        let poly = self.polygon(&lit)?;
        let args = poly.args().to_vec();
        let n = args.len();
        let idx = |i: i64| py_idx(i, n);
        if self.polygon_is_convex(&poly)? {
            let mut orientation: Option<Option<bool>> = None;
            for i in -(n as i64)..1 {
                let a = &args[idx(i)];
                let b = &args[idx(i + 1) % n];
                let (ax, ay) = (&a.args()[0], &a.args()[1]);
                let (bx, by) = (&b.args()[0], &b.args()[1]);
                let t = self.sub(
                    &self.mul([self.neg(ay)?, self.sub(bx, ax)?])?,
                    &self.mul([self.neg(ax)?, self.sub(by, ay)?])?,
                )?;
                let test = crate::assume::facts(&t).negative();
                match orientation {
                    None => orientation = Some(test),
                    Some(o) if test != o => return Ok(Some(false)),
                    _ => {}
                }
            }
            return Ok(Some(true));
        }
        let mut hit_odd = false;
        let (mut p1x, mut p1y) = (args[0].args()[0].clone(), args[0].args()[1].clone());
        let zero = self.zero();
        for i in (-(n as i64) + 1)..1 {
            let a = &args[idx(i) % n];
            let (p2x, p2y) = (a.args()[0].clone(), a.args()[1].clone());
            if self.g_is_gt(&zero, &self.gmin(&[p1y.clone(), p2y.clone()])?)?
                && self.g_is_le(&zero, &self.gmax(&[p1y.clone(), p2y.clone()])?)?
                && self.g_is_le(&zero, &self.gmax(&[p1x.clone(), p2x.clone()])?)?
                && p1y != p2y
            {
                let xinters = self.add([
                    self.div(
                        &self.mul([self.neg(&p1y)?, self.sub(&p2x, &p1x)?])?,
                        &self.sub(&p2y, &p1y)?,
                    )?,
                    p1x.clone(),
                ])?;
                if p1x == p2x || self.g_is_le(&zero, &xinters)? {
                    hit_odd = !hit_odd;
                }
            }
            p1x = p2x;
            p1y = p2y;
        }
        Ok(Some(hit_odd))
    }
    fn polygon_arbitrary_point(&self, p: &Expr, parameter: &GArg) -> Result<Expr> {
        let t = self.parameter_symbol(p, parameter, "t")?;
        self.polygon_point_at(p, &t, parameter)
    }
    fn polygon_parameter_value(
        &self,
        p: &Expr,
        other: &GArg,
        t: &Expr,
    ) -> Result<Vec<(Expr, Expr)>> {
        let other = match other {
            GArg::Expr(e) if super::is_geom(e) => e.clone(),
            _ => self.to_point(other, Some(2))?,
        };
        if !is_point(&other) {
            return Err(value_error("other must be a point"));
        }
        if !self.free_symbols(&other).is_empty() {
            return Err(super::not_implemented("non-numeric coordinates"));
        }
        let tt = self.real_dummy("polygon_dummy");
        let pw = self.polygon_point_at(p, &tt, &GArg::Expr(tt.clone()))?;
        let mut unknown = false;
        for pair in pw.args() {
            let (pt, cond) = (&pair.args()[0], &pair.args()[1]);
            let diff = self.psub(pt, &other)?;
            let flags = SolveFlags {
                dict: true,
                ..SolveFlags::default()
            };
            let solved = self.solve(diff.args().to_vec(), false, vec![tt.clone()], true, flags);
            let sols = match solved {
                Ok(SolveOutput::Dicts(v)) => v,
                Ok(_) => vec![],
                // The point can still be seen to be on another side.
                Err(crate::error::Error::NotImplemented(_)) => {
                    unknown = true;
                    continue;
                }
                Err(e) => return Err(e),
            };
            if sols.is_empty() {
                continue;
            }
            let value = sol_get(&sols[0], &tt);
            let c = self.gsimp(&self.gsubs(cond, &tt, &value)?)?;
            if super::fuzzy(&c) == Some(true) {
                return Ok(vec![(t.clone(), value)]);
            }
            unknown = true;
        }
        let name = crate::order::class_name(p).to_string();
        if unknown {
            return Err(value_error(format!("Given point may not be on {name}")));
        }
        Err(value_error(format!("Given point is not on {name}")))
    }
    fn polygon_intersection(&self, p: &Expr, o: &GArg) -> Result<Vec<Expr>> {
        let k = match o {
            GArg::Expr(e) if class(e).is_some_and(GeomClass::is_polygon) => {
                self.polygon_sides(e)?
            }
            GArg::Expr(e) => vec![e.clone()],
            _ => vec![self.to_point(o, None)?],
        };
        let mut result: Vec<Expr> = vec![];
        for side in self.polygon_sides(p)? {
            for side1 in &k {
                result.extend(self.entity_intersection(&side, &GArg::Expr(side1.clone()))?);
            }
        }
        let result = super::point::uniq(result);
        let mut points: Vec<Expr> = result.iter().filter(|e| is_point(e)).cloned().collect();
        let segments: Vec<Expr> = result
            .iter()
            .filter(|e| class(e).is_some_and(GeomClass::is_segment))
            .cloned()
            .collect();
        if !points.is_empty() && !segments.is_empty() {
            let mut inside = vec![];
            for pt in &points {
                for s in &segments {
                    if self.linear_in(s, pt)? {
                        inside.push(pt.clone());
                    }
                }
            }
            for i in super::point::uniq(inside) {
                if let Some(pos) = points.iter().position(|q| *q == i) {
                    points.remove(pos);
                }
            }
            let mut out = segments;
            out.extend(points);
            crate::order::ordered(&mut out);
            return Ok(out);
        }
        let mut out = result;
        crate::order::ordered(&mut out);
        Ok(out)
    }
    fn polygon_cut_section(&self, p: &Expr, line: &Expr) -> Result<(Option<Expr>, Option<Expr>)> {
        if !matches!(class(line), Some(G::Line2D | G::Ray2D | G::Segment2D)) {
            return Err(crate::Error::Type(format!(
                "a polygon is cut by a line, not by a {}",
                crate::order::class_name(line)
            )));
        }
        let inter = self.polygon_intersection(p, &GArg::Expr(line.clone()))?;
        if inter.is_empty() {
            return Err(value_error("This line does not intersect the polygon"));
        }
        // A ray or a segment cuts as the whole line does.
        let line = &self.line(&line.args()[0], &line.args()[1])?;
        let mut points = self.polygon_vertices(p)?;
        points.push(points[0].clone());
        let x = self.real_dummy("polygon_dummy");
        let y = self.real_dummy("polygon_dummy");
        let eq = self.line_equation_xy(line, &x, &y)?;
        let a = self.polygon_coeff_of(&eq, &x)?;
        let b = self.polygon_coeff_of(&eq, &y)?;
        let mut upper = vec![];
        let mut lower = vec![];
        let mut prev = true;
        let mut prev_point: Option<Expr> = None;
        for point in &points {
            let compare = if super::py_truthy(&b) {
                let s = self.gsubs(
                    &self.gsubs(&eq, &x, &point.args()[0])?,
                    &y,
                    &point.args()[1],
                )?;
                self.div(&s, &b)?
            } else {
                self.div(&self.gsubs(&eq, &x, &point.args()[0])?, &a)?
            };
            if self.g_is_gt(&compare, &self.zero())? {
                if !prev {
                    let edge = self.line(point, prev_point.as_ref().expect("set"))?;
                    let np = self.entity_intersection(&edge, &GArg::Expr(line.clone()))?;
                    upper.push(np[0].clone());
                    lower.push(np[0].clone());
                }
                upper.push(point.clone());
                prev = true;
            } else {
                if prev && let Some(pp) = &prev_point {
                    let edge = self.line(point, pp)?;
                    let np = self.entity_intersection(&edge, &GArg::Expr(line.clone()))?;
                    upper.push(np[0].clone());
                    lower.push(np[0].clone());
                }
                lower.push(point.clone());
                prev = false;
            }
            prev_point = Some(point.clone());
        }
        let make = |v: &[Expr]| -> Result<Option<Expr>> {
            if v.is_empty() {
                return Ok(None);
            }
            let q = self.polygon(v)?;
            Ok(class(&q).is_some_and(GeomClass::is_polygon).then_some(q))
        };
        Ok((make(&upper)?, make(&lower)?))
    }
    fn polygon_contains(&self, p: &Expr, o: &Expr) -> Result<bool> {
        match class(o) {
            Some(g) if g.is_polygon() => self.polygon_eq(p, o),
            Some(g) if g.is_segment() => {
                for s in self.polygon_sides(p)? {
                    if self.linear_contains(&s, &GArg::Expr(o.clone()))? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Some(g) if g.is_point() => {
                if self.polygon_vertices(p)?.contains(o) {
                    return Ok(true);
                }
                for s in self.polygon_sides(p)? {
                    if self.linear_in(&s, o)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }
    fn polygon_canonical(&self, p: &Expr) -> Vec<Expr> {
        let args = p.args().to_vec();
        if class(p) == Some(G::RegularPolygon) {
            // RegularPolygon compares its arguments.
        }
        let ref_list = |list: &[Expr]| -> (Vec<usize>, Vec<Expr>) {
            let mut uniq = super::point::uniq(list.to_vec());
            crate::order::ordered(&mut uniq);
            let idx = list
                .iter()
                .map(|x| uniq.iter().position(|u| u == x).expect("present"))
                .collect();
            (idx, uniq)
        };
        let (s1, d) = ref_list(&args);
        let r_nor = least_rotation_of(&s1);
        let rev: Vec<Expr> = args.iter().rev().cloned().collect();
        let (s2, _) = ref_list(&rev);
        let r_rev = least_rotation_of(&s2);
        let r = if r_nor < r_rev { r_nor } else { r_rev };
        r.into_iter().map(|i| d[i].clone()).collect()
    }
    fn polygon_eq(&self, p: &Expr, q: &Expr) -> Result<bool> {
        if class(p) != class(q) {
            return Ok(false);
        }
        if class(p) == Some(G::RegularPolygon) {
            return Ok(p == q);
        }
        Ok(self.polygon_canonical(p) == self.polygon_canonical(q))
    }
    fn polygon_bisectors(&self, p: &Expr, prec: Option<i64>) -> Result<Vec<(Expr, Expr)>> {
        let mut pts = p.args().to_vec();
        pts.push(pts[0].clone());
        if self.is_clockwise(&pts[0], &pts[1], &pts[2])? {
            pts.reverse();
        }
        let mut out = vec![];
        for (v, a) in self.polygon_angles(p)? {
            let i = pts.iter().position(|q| *q == v).expect("vertex");
            let n = self.normalize_dimension(&[pts[i].clone(), pts[i + 1].clone()], None, None)?;
            let half = self.div(&a, &self.integer(2))?;
            let ray = self.ray(&n[0], &n[1])?;
            let ray = self.entity_rotate(&ray, &half, &GArg::Expr(v.clone()))?;
            let dir = self.linear_direction(&ray)?;
            let len = self.point_distance(
                &dir,
                &GArg::Seq(vec![GArg::Expr(self.zero()), GArg::Expr(self.zero())]),
            )?;
            let r1 = ray.args()[0].clone();
            let mut ray = self.ray(&r1, &self.padd(&r1, &self.point_div(&dir, &len)?)?)?;
            if let Some(n) = prec {
                let q = self.point_evalf(&ray.args()[1], n)?;
                ray = self.ray(&ray.args()[0], &q)?;
            }
            out.push((v, ray));
        }
        Ok(out)
    }
    fn polygon_svg(&self, p: &Expr, scale_factor: f64, fill: &str) -> Result<String> {
        let verts = self.polygon_vertices(p)?;
        let coords = verts
            .iter()
            .map(|v| {
                let n = self.point_evalf(v, 15)?;
                Ok(format!(
                    "{},{}",
                    crate::display::to_str(&n.args()[0]),
                    crate::display::to_str(&n.args()[1])
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        let path = format!("M {} L {} z", coords[0], coords[1..].join(" L "));
        Ok(format!(
            "<path fill-rule=\"evenodd\" fill=\"{fill}\" stroke=\"#555555\" stroke-width=\"{}\" opacity=\"0.6\" d=\"{path}\" />",
            super::linear::methods::py_float(2.0 * scale_factor)
        ))
    }
    fn geom_rad(&self, d: &Expr) -> Result<Expr> {
        self.div(&self.mul([d.clone(), self.gpi()])?, &self.integer(180))
    }
    fn geom_deg(&self, r: &Expr) -> Result<Expr> {
        self.mul([self.div(r, &self.gpi())?, self.integer(180)])
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolygonContextInternal {
    /// The entity of the reduced vertices: a `Polygon`, `Triangle`,
    /// `Segment` or `Point`.
    fn polygon_of(&self, vertices: Vec<Expr>, kw: &Kw) -> Result<Expr>;
    /// `Polygon(*points)` of points.
    fn polygon(&self, pts: &[Expr]) -> Result<Expr>;
    /// `Polygon._is_clockwise(a, b, c)`.
    fn is_clockwise(&self, a: &Expr, b: &Expr, c: &Expr) -> Result<bool>;
    fn polygon_point_at(&self, p: &Expr, t: &Expr, parameter: &GArg) -> Result<Expr>;
    /// `e.coeff(x)`.
    fn polygon_coeff_of(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `tan(rad(d))`.
    fn slope_deg(&self, d: &Expr) -> Result<Expr>;
}

impl PolygonContextInternal for crate::Context {
    fn polygon_of(&self, vertices: Vec<Expr>, kw: &Kw) -> Result<Expr> {
        match vertices.len() {
            n if n > 3 => Ok(self.geom(G::Polygon, vertices)),
            3 => self.triangle_new(
                &vertices.into_iter().map(GArg::Expr).collect::<Vec<_>>(),
                kw,
            ),
            2 => self.segment(&vertices[0], &vertices[1]),
            _ => self.gpoint_new(
                &vertices.into_iter().map(GArg::Expr).collect::<Vec<_>>(),
                &PointKw::default(),
            ),
        }
    }
    fn polygon(&self, pts: &[Expr]) -> Result<Expr> {
        self.polygon_new(
            &pts.iter().cloned().map(GArg::Expr).collect::<Vec<_>>(),
            &[],
        )
    }
    fn is_clockwise(&self, a: &Expr, b: &Expr, c: &Expr) -> Result<bool> {
        let ba = self.psub(b, a)?;
        let ca = self.psub(c, a)?;
        let t = self.sub(
            &self.mul([ba.args()[0].clone(), ca.args()[1].clone()])?,
            &self.mul([ca.args()[0].clone(), ba.args()[1].clone()])?,
        )?;
        let t = self.gsimp(&t)?;
        crate::assume::facts(&t)
            .nonpositive()
            .ok_or_else(|| value_error("Can't determine orientation"))
    }
    fn polygon_point_at(&self, p: &Expr, t: &Expr, parameter: &GArg) -> Result<Expr> {
        let perimeter = self.polygon_perimeter(p)?;
        let mut start = self.zero();
        let mut pairs = vec![];
        for s in self.polygon_sides(p)? {
            let frac = self.div(&self.linear_length(&s)?, &perimeter)?;
            let end = self.add([start.clone(), frac.clone()])?;
            let ap = self.linear_point_at(&s, &self.real_symbol(parameter, "t")?)?;
            let tt = self.real_symbol(parameter, "t")?;
            let sub = self.div(&self.sub(t, &start)?, &frac)?;
            let pt = self.geom_subs(&ap, &tt, &sub)?;
            let cond = self.gand(vec![self.gle(&start, t)?, self.glt(t, &end)?])?;
            pairs.push((pt, cond));
            start = end;
        }
        self.gpiecewise(pairs)
    }
    fn polygon_coeff_of(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        Ok(self.expr_coeff(e, x))
    }
    fn slope_deg(&self, d: &Expr) -> Result<Expr> {
        self.func(Func::Tan, &[self.geom_rad(d)?])
    }
}
