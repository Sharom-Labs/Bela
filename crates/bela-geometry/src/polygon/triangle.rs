//! `Triangle(p1, p2, p3)`, and the triangles of `sss`, `asa` and `sas`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::{GArg, GeomClass, Kw, class, geometry_error, kwarg};
use super::point_kw;
use crate::error::Result;
use crate::expr::{Expr, Func};

use GeomClass as G;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolygonTriangleContext {
    /// `Triangle(*args, **kwargs)`.
    fn triangle_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr>;
    /// `t1.is_similar(t2)`.
    fn triangle_is_similar(&self, t1: &Expr, t2: &Expr) -> Result<bool>;
    /// `t.is_equilateral()`.
    fn triangle_is_equilateral(&self, t: &Expr) -> Result<bool>;
    /// `t.is_isosceles()`.
    fn triangle_is_isosceles(&self, t: &Expr) -> Result<bool>;
    /// `t.is_scalene()`.
    fn triangle_is_scalene(&self, t: &Expr) -> Result<bool>;
    /// `t.is_right()`.
    fn triangle_is_right(&self, t: &Expr) -> Result<bool>;
    /// `t.altitudes`.
    fn triangle_altitudes(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `t.orthocenter`.
    fn triangle_orthocenter(&self, t: &Expr) -> Result<Expr>;
    /// `t.circumcenter`.
    fn triangle_circumcenter(&self, t: &Expr) -> Result<Expr>;
    /// `t.circumradius`.
    fn triangle_circumradius(&self, t: &Expr) -> Result<Expr>;
    /// `t.circumcircle`.
    fn triangle_circumcircle(&self, t: &Expr) -> Result<Expr>;
    /// `t.bisectors()`.
    fn triangle_bisectors(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `t.incenter`.
    fn triangle_incenter(&self, t: &Expr) -> Result<Expr>;
    /// `t.inradius`.
    fn triangle_inradius(&self, t: &Expr) -> Result<Expr>;
    /// `t.incircle`.
    fn triangle_incircle(&self, t: &Expr) -> Result<Expr>;
    /// `t.exradii`: `{side: radius}`.
    fn triangle_exradii(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `t.excenters`: `{side: point}`.
    fn triangle_excenters(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `t.medians`.
    fn triangle_medians(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `t.medial`.
    fn triangle_medial(&self, t: &Expr) -> Result<Expr>;
    /// `t.nine_point_circle`.
    fn triangle_nine_point_circle(&self, t: &Expr) -> Result<Expr>;
    /// `t.eulerline`.
    fn triangle_eulerline(&self, t: &Expr) -> Result<Expr>;
    /// `_asa(d1, l, d2)`.
    fn triangle_asa(&self, d1: &Expr, l: &Expr, d2: &Expr) -> Result<Expr>;
    /// `_sss(l1, l2, l3)`: `None` when there is no such triangle.
    fn triangle_sss(&self, l1: &Expr, l2: &Expr, l3: &Expr) -> Result<Expr>;
    /// `_sas(l1, d, l2)`.
    fn triangle_sas(&self, l1: &Expr, d: &Expr, l2: &Expr) -> Result<Expr>;
}

impl PolygonTriangleContext for crate::Context {
    fn triangle_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr> {
        if args.len() != 3 {
            for (name, which) in [("sss", 0), ("asa", 1), ("sas", 2)] {
                if let Some(v) = kwarg(kw, name) {
                    let items = super::super::point::seq_items(v)
                        .ok_or_else(|| super::super::type_error("expecting a sequence"))?;
                    let vals = items
                        .iter()
                        .map(|a| self.gsimp(&self.sympify_arg(a)?))
                        .collect::<Result<Vec<_>>>()?;
                    return match which {
                        0 => self.triangle_sss(&vals[0], &vals[1], &vals[2]),
                        1 => self.triangle_asa(&vals[0], &vals[1], &vals[2]),
                        _ => self.triangle_sas(&vals[0], &vals[1], &vals[2]),
                    };
                }
            }
            return Err(geometry_error(
                "Triangle instantiates with three points or a valid keyword.",
            ));
        }
        let pkw = point_kw(kw);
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
        if nodup.len() == 3
            && let Some((a, c)) = self.collinear_extremes(&nodup)?
        {
            nodup = vec![a, c];
        }
        let vertices = nodup;
        match vertices.len() {
            3 => Ok(self.geom(G::Triangle, vertices)),
            2 => self.segment(&vertices[0], &vertices[1]),
            _ => self.gpoint_new(
                &vertices.into_iter().map(GArg::Expr).collect::<Vec<_>>(),
                &Default::default(),
            ),
        }
    }
    fn triangle_is_similar(&self, t1: &Expr, t2: &Expr) -> Result<bool> {
        if !class(t2).is_some_and(GeomClass::is_polygon) {
            return Ok(false);
        }
        let s1 = self.side_lengths(t1)?;
        let s2 = self.side_lengths(t2)?;
        if s2.len() != 3 {
            return Err(super::super::type_error(
                "_are_similar() takes 6 positional arguments",
            ));
        }
        let similar = |u: [&Expr; 3]| -> Result<bool> {
            let e1 = self.gsimp(&self.div(u[0], &s2[0])?)?;
            let e2 = self.gsimp(&self.div(u[1], &s2[1])?)?;
            let e3 = self.gsimp(&self.div(u[2], &s2[2])?)?;
            Ok(e1 == e2 && e2 == e3)
        };
        let (a, b, c) = (&s1[0], &s1[1], &s1[2]);
        for perm in [
            [a, b, c],
            [a, c, b],
            [b, a, c],
            [b, c, a],
            [c, a, b],
            [c, b, a],
        ] {
            if similar(perm)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn triangle_is_equilateral(&self, t: &Expr) -> Result<bool> {
        let s = self.side_lengths(t)?;
        Ok(s.iter().all(|x| *x == s[0]))
    }
    fn triangle_is_isosceles(&self, t: &Expr) -> Result<bool> {
        let s = self.side_lengths(t)?;
        Ok(super::super::point::uniq(s.clone()).len() < s.len())
    }
    fn triangle_is_scalene(&self, t: &Expr) -> Result<bool> {
        Ok(!self.triangle_is_isosceles(t)?)
    }
    fn triangle_is_right(&self, t: &Expr) -> Result<bool> {
        let s = self.polygon_sides(t)?;
        for (i, j) in [(0, 1), (1, 2), (0, 2)] {
            if self.linear_is_perpendicular(&s[i], &s[j])? == Some(true) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn triangle_altitudes(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let s = self.polygon_sides(t)?;
        let v = t.args();
        Ok(vec![
            (
                v[0].clone(),
                self.linear_perpendicular_segment(&s[1], &GArg::Expr(v[0].clone()))?,
            ),
            (
                v[1].clone(),
                self.linear_perpendicular_segment(&s[2], &GArg::Expr(v[1].clone()))?,
            ),
            (
                v[2].clone(),
                self.linear_perpendicular_segment(&s[0], &GArg::Expr(v[2].clone()))?,
            ),
        ])
    }
    fn triangle_orthocenter(&self, t: &Expr) -> Result<Expr> {
        let a = self.triangle_altitudes(t)?;
        let l0 = self.line_new(&[GArg::Expr(a[0].1.clone())], &[])?;
        let l1 = self.line_new(&[GArg::Expr(a[1].1.clone())], &[])?;
        Ok(self.linear_intersection(&l0, &GArg::Expr(l1))?[0].clone())
    }
    fn triangle_circumcenter(&self, t: &Expr) -> Result<Expr> {
        let s = self.polygon_sides(t)?;
        let a = self.segment_perpendicular_bisector(&s[0], &GArg::None)?;
        let b = self.segment_perpendicular_bisector(&s[1], &GArg::None)?;
        Ok(self.linear_intersection(&a, &GArg::Expr(b))?[0].clone())
    }
    fn triangle_circumradius(&self, t: &Expr) -> Result<Expr> {
        self.point_distance(
            &self.triangle_circumcenter(t)?,
            &GArg::Expr(t.args()[0].clone()),
        )
    }
    fn triangle_circumcircle(&self, t: &Expr) -> Result<Expr> {
        self.circle2(
            &self.triangle_circumcenter(t)?,
            &self.triangle_circumradius(t)?,
        )
    }
    fn triangle_bisectors(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let s = self
            .polygon_sides(t)?
            .iter()
            .map(|l| self.line_new(&[GArg::Expr(l.clone())], &[]))
            .collect::<Result<Vec<_>>>()?;
        let v = t.args();
        let c = self.triangle_incenter(t)?;
        let mut out = vec![];
        for (vi, si) in [(0, 1), (1, 2), (2, 0)] {
            let l = self.line(&v[vi], &c)?;
            let hit = self.linear_intersection(&l, &GArg::Expr(s[si].clone()))?[0].clone();
            out.push((v[vi].clone(), self.segment(&v[vi], &hit)?));
        }
        Ok(out)
    }
    fn triangle_incenter(&self, t: &Expr) -> Result<Expr> {
        let s = self.side_lengths(t)?;
        let l = [s[1].clone(), s[2].clone(), s[0].clone()];
        let p = self.add(l.iter().cloned())?;
        let v = t.args();
        let dot = |i: usize| -> Result<Expr> {
            self.add(
                (0..3)
                    .map(|k| self.mul([l[k].clone(), v[k].args()[i].clone()]))
                    .collect::<Result<Vec<_>>>()?,
            )
        };
        let x = self.gsimp(&self.div(&dot(0)?, &p)?)?;
        let y = self.gsimp(&self.div(&dot(1)?, &p)?)?;
        self.pt(vec![x, y])
    }
    fn triangle_inradius(&self, t: &Expr) -> Result<Expr> {
        let a = self.mul([self.integer(2), self.unsigned_area(t)?])?;
        self.gsimp(&self.div(&a, &self.polygon_perimeter(t)?)?)
    }
    fn triangle_incircle(&self, t: &Expr) -> Result<Expr> {
        self.circle2(&self.triangle_incenter(t)?, &self.triangle_inradius(t)?)
    }
    fn triangle_exradii(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let sides = self.polygon_sides(t)?;
        let l = self.side_lengths(t)?;
        let s = self.div(&self.add(l.iter().cloned())?, &self.integer(2))?;
        let area = self.unsigned_area(t)?;
        (0..3)
            .map(|i| {
                let r = self.gsimp(&self.div(&area, &self.sub(&s, &l[i])?)?)?;
                Ok((sides[i].clone(), r))
            })
            .collect()
    }
    fn triangle_excenters(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let sides = self.polygon_sides(t)?;
        let l = self.side_lengths(t)?;
        // Opposite-vertex lengths; master #28262 also divides the entire
        // signed barycentric numerator rather than only its last term.
        let (a, b, c) = (&l[1], &l[2], &l[0]);
        let v = t.args();
        let coord = |k: usize, signs: [i64; 3]| -> Result<Expr> {
            let x: Vec<Expr> = v.iter().map(|p| p.args()[k].clone()).collect();
            let den = self.add([
                self.mul([self.integer(signs[0]), a.clone()])?,
                self.mul([self.integer(signs[1]), b.clone()])?,
                self.mul([self.integer(signs[2]), c.clone()])?,
            ])?;
            let e = self.add([
                self.mul([self.mul([self.integer(signs[0]), a.clone()])?, x[0].clone()])?,
                self.mul([self.mul([self.integer(signs[1]), b.clone()])?, x[1].clone()])?,
                self.mul([self.mul([self.integer(signs[2]), c.clone()])?, x[2].clone()])?,
            ])?;
            self.gsimp(&self.div(&e, &den)?)
        };
        let signs = [[-1, 1, 1], [1, -1, 1], [1, 1, -1]];
        (0..3)
            .map(|side| {
                // The side from vertex i to vertex i + 1 is opposite i + 2.
                let i = (side + 2) % 3;
                let p = self.pt(vec![coord(0, signs[i])?, coord(1, signs[i])?])?;
                Ok((sides[side].clone(), p))
            })
            .collect()
    }
    fn triangle_medians(&self, t: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let s = self.polygon_sides(t)?;
        let v = t.args();
        let mut out = vec![];
        for (vi, si) in [(0, 1), (1, 2), (2, 0)] {
            let m = self.segment_midpoint(&s[si])?;
            out.push((v[vi].clone(), self.segment(&v[vi], &m)?));
        }
        Ok(out)
    }
    fn triangle_medial(&self, t: &Expr) -> Result<Expr> {
        let s = self.polygon_sides(t)?;
        let m = s
            .iter()
            .map(|x| self.segment_midpoint(x))
            .collect::<Result<Vec<_>>>()?;
        self.triangle(&m[0], &m[1], &m[2])
    }
    fn triangle_nine_point_circle(&self, t: &Expr) -> Result<Expr> {
        let m = self.triangle_medial(t)?;
        let v = self.polygon_vertices(&m)?;
        self.circle_new(&v.into_iter().map(GArg::Expr).collect::<Vec<_>>(), &[])
    }
    fn triangle_eulerline(&self, t: &Expr) -> Result<Expr> {
        if self.triangle_is_equilateral(t)? {
            return self.triangle_orthocenter(t);
        }
        self.line(
            &self.triangle_orthocenter(t)?,
            &self.triangle_circumcenter(t)?,
        )
    }
    fn triangle_asa(&self, d1: &Expr, l: &Expr, d2: &Expr) -> Result<Expr> {
        let rest = self.sub(&self.integer(180), &self.add([d1.clone(), d2.clone()])?)?;
        if crate::assume::facts(&rest).nonpositive() == Some(true) {
            return Err(geometry_error(
                "The angles and the side given do not determine a triangle.",
            ));
        }
        let o = self.pt_ints(&[0, 0])?;
        let a = self.line_slope(&o, &self.slope_deg(d1)?)?;
        let lp = self.pt(vec![l.clone(), self.zero()])?;
        let b = self.line_slope(&lp, &self.slope_deg(&self.sub(&self.integer(180), d2)?)?)?;
        let xy = match self.linear_intersection(&a, &GArg::Expr(b))?.first() {
            // Parallel sides do not meet; collinear ones share a whole line.
            Some(p) if class(p) == Some(G::Point2D) => p.clone(),
            _ => {
                return Err(geometry_error(
                    "The angles and the side given do not determine a triangle.",
                ));
            }
        };
        self.triangle(&o, &lp, &xy)
    }
    fn triangle_sss(&self, l1: &Expr, l2: &Expr, l3: &Expr) -> Result<Expr> {
        let o = self.pt_ints(&[0, 0])?;
        let c1 = self.circle2(&o, l3)?;
        let p = self.pt(vec![l1.clone(), self.zero()])?;
        let c2 = self.circle2(&p, l2)?;
        let inter = self.entity_intersection(&c1, &GArg::Expr(c2))?;
        let inter: Vec<Expr> = inter
            .into_iter()
            .filter(|a| crate::assume::facts(&a.args()[1]).nonnegative() == Some(true))
            .collect();
        let Some(pt) = inter.first() else {
            return Err(super::super::value_error(super::super::NONE_RESULT));
        };
        self.triangle(&o, &p, pt)
    }
    fn triangle_sas(&self, l1: &Expr, d: &Expr, l2: &Expr) -> Result<Expr> {
        let p1 = self.pt_ints(&[0, 0])?;
        let p2 = self.pt(vec![l2.clone(), self.zero()])?;
        let r = self.geom_rad(d)?;
        let p3 = self.pt(vec![
            self.mul([self.func(Func::Cos, std::slice::from_ref(&r))?, l1.clone()])?,
            self.mul([self.func(Func::Sin, std::slice::from_ref(&r))?, l1.clone()])?,
        ])?;
        self.triangle(&p1, &p2, &p3)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolygonTriangleContextInternal {
    /// `Triangle(*points)`.
    fn triangle_from_points(&self, pts: &[Expr]) -> Result<Expr>;
    fn triangle(&self, a: &Expr, b: &Expr, c: &Expr) -> Result<Expr>;
    /// The side lengths of a triangle.
    fn side_lengths(&self, t: &Expr) -> Result<Vec<Expr>>;
    /// The area of a polygon, positive for either orientation.
    fn unsigned_area(&self, t: &Expr) -> Result<Expr>;
    /// The two ends of the segment that collinear points span; `None` when
    /// the points are not collinear. An error when the order of symbolic
    /// points on their line is unknown.
    fn collinear_extremes(&self, pts: &[Expr]) -> Result<Option<(Expr, Expr)>>;
}

impl PolygonTriangleContextInternal for crate::Context {
    fn triangle_from_points(&self, pts: &[Expr]) -> Result<Expr> {
        self.triangle_new(
            &pts.iter().cloned().map(GArg::Expr).collect::<Vec<_>>(),
            &[],
        )
    }
    fn triangle(&self, a: &Expr, b: &Expr, c: &Expr) -> Result<Expr> {
        self.triangle_from_points(&[a.clone(), b.clone(), c.clone()])
    }
    fn side_lengths(&self, t: &Expr) -> Result<Vec<Expr>> {
        self.polygon_sides(t)?
            .iter()
            .map(|s| self.linear_length(s))
            .collect()
    }
    fn unsigned_area(&self, t: &Expr) -> Result<Expr> {
        self.gabs(&self.polygon_area(t)?)
    }
    fn collinear_extremes(&self, pts: &[Expr]) -> Result<Option<(Expr, Expr)>> {
        if pts.len() < 2 || !self.collinear(pts)? {
            return Ok(None);
        }
        // `q` lies between `a` and `c` when (a - q).(c - q) <= 0.
        let between = |a: &Expr, q: &Expr, c: &Expr| -> Result<Option<bool>> {
            let (u, v) = (self.psub(a, q)?, self.psub(c, q)?);
            let dot = self.add(
                u.args()
                    .iter()
                    .zip(v.args())
                    .map(|(x, y)| self.mul([x.clone(), y.clone()]))
                    .collect::<Result<Vec<_>>>()?,
            )?;
            Ok(crate::assume::facts(&self.gsimp(&dot)?).nonpositive())
        };
        for (i, a) in pts.iter().enumerate() {
            for c in &pts[i + 1..] {
                let mut all = true;
                for q in pts {
                    if q != a && q != c && between(a, q, c)? != Some(true) {
                        all = false;
                        break;
                    }
                }
                if all {
                    return Ok(Some((a.clone(), c.clone())));
                }
            }
        }
        Err(geometry_error(
            "The order of the collinear points on their line is not known.",
        ))
    }
}
