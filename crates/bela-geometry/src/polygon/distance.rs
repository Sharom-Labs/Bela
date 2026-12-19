//! `Polygon.distance`: exact boundary distance for nonintersecting convex
//! rational polygons, with the compatibility path for other coordinates.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::{GArg, GeomClass, class, is_point, not_implemented, warn};
use crate::error::Result;
use crate::expr::Expr;
#[path = "distance/rational.rs"]
mod rational;

/// `{vertex: [neighbours]}` built from the sides, in insertion order.
type Connections = Vec<(Expr, Vec<Expr>)>;

fn connect(c: &mut Connections, a: &Expr, b: &Expr) {
    match c.iter_mut().find(|(k, _)| k == a) {
        Some((_, v)) => v.push(b.clone()),
        None => c.push((a.clone(), vec![b.clone()])),
    }
}

fn get<'a>(c: &'a Connections, k: &Expr) -> &'a [Expr] {
    c.iter()
        .find(|(a, _)| a == k)
        .map(|(_, v)| v.as_slice())
        .expect("a vertex")
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolygonDistanceContext {
    /// `p.distance(o)`.
    fn polygon_distance(&self, p: &Expr, o: &GArg) -> Result<Expr>;
}

impl PolygonDistanceContext for crate::Context {
    fn polygon_distance(&self, p: &Expr, o: &GArg) -> Result<Expr> {
        let GArg::Expr(o) = o else {
            return Err(not_implemented(""));
        };
        if is_point(o) {
            let mut dist = self.ginf();
            for side in self.polygon_sides(p)? {
                let current = self.linear_distance(&side, &GArg::Expr(o.clone()))?;
                if current.is_zero() {
                    return Ok(self.zero());
                }
                if self.g_is_lt(&current, &dist)? {
                    dist = current;
                }
            }
            return Ok(dist);
        }
        if class(o).is_some_and(GeomClass::is_polygon)
            && self.polygon_is_convex(p)?
            && self.polygon_is_convex(o)?
        {
            return self.do_poly_distance(p, o);
        }
        Err(not_implemented(""))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolygonDistanceContextInternal {
    fn do_poly_distance(&self, e1: &Expr, e2: &Expr) -> Result<Expr>;
}

impl PolygonDistanceContextInternal for crate::Context {
    fn do_poly_distance(&self, e1: &Expr, e2: &Expr) -> Result<Expr> {
        let c1 = self.polygon_centroid(e1)?;
        let c2 = self.polygon_centroid(e2)?;
        let max_radius = |c: &Expr, e: &Expr| -> Result<Expr> {
            let mut m = self.zero();
            for v in self.polygon_vertices(e)? {
                let r = self.point_distance(c, &GArg::Expr(v))?;
                if self.g_is_lt(&m, &r)? {
                    m = r;
                }
            }
            Ok(m)
        };
        let r1 = max_radius(&c1, e1)?;
        let r2 = max_radius(&c2, e2)?;
        let center_dist = self.point_distance(&c1, &GArg::Expr(c2.clone()))?;
        if self.g_is_le(&center_dist, &self.add([r1, r2])?)? {
            warn("Polygons may intersect producing erroneous output");
        }
        if let Some(d2) = rational::squared_distance(self, e1, e2)? {
            return self.sqrt(&self.number_rat(d2));
        }
        let neg_inf = self.special(crate::expr::Special::NegativeInfinity);
        let mut e1_ymax = self.pt(vec![self.zero(), neg_inf])?;
        let mut e2_ymin = self.pt(vec![self.zero(), self.ginf()])?;
        for v in self.polygon_vertices(e1)? {
            let (vx, vy) = (&v.args()[0], &v.args()[1]);
            let (mx, my) = (e1_ymax.args()[0].clone(), e1_ymax.args()[1].clone());
            if self.g_is_gt(vy, &my)? || (*vy == my && self.g_is_gt(vx, &mx)?) {
                e1_ymax = v.clone();
            }
        }
        for v in self.polygon_vertices(e2)? {
            let (vx, vy) = (&v.args()[0], &v.args()[1]);
            let (mx, my) = (e2_ymin.args()[0].clone(), e2_ymin.args()[1].clone());
            if self.g_is_lt(vy, &my)? || (*vy == my && self.g_is_lt(vx, &mx)?) {
                e2_ymin = v.clone();
            }
        }
        let mut min_dist = self.point_distance(&e1_ymax, &GArg::Expr(e2_ymin.clone()))?;
        let mut con1: Connections = vec![];
        let mut con2: Connections = vec![];
        for side in self.polygon_sides(e1)? {
            connect(&mut con1, &side.args()[0], &side.args()[1]);
            connect(&mut con1, &side.args()[1], &side.args()[0]);
        }
        for side in self.polygon_sides(e2)? {
            connect(&mut con2, &side.args()[0], &side.args()[1]);
            connect(&mut con2, &side.args()[1], &side.args()[0]);
        }
        let mut e1_current = e1_ymax.clone();
        let mut e2_current = e2_ymin.clone();
        let support_line = self.line(&self.pt_ints(&[0, 0])?, &self.pt_ints(&[1, 0])?)?;
        let angle = |sl: &Expr, a: &Expr, b: &Expr| -> Result<Expr> {
            self.linear_angle_between(sl, &self.line(a, b)?, false)
        };
        let dist = |a: &Expr, b: &Expr| self.point_distance(a, &GArg::Expr(b.clone()));
        let pick = |cur: &Expr, cons: &Connections, smaller: bool| -> Result<Expr> {
            let n = get(cons, cur);
            let (p1, p2) = (&n[0], &n[1]);
            let a1 = angle(&support_line, cur, p1)?;
            let a2 = angle(&support_line, cur, p2)?;
            let (first, second) = if smaller {
                (self.g_is_lt(&a1, &a2)?, self.g_is_lt(&a2, &a1)?)
            } else {
                (self.g_is_gt(&a1, &a2)?, self.g_is_gt(&a2, &a1)?)
            };
            if first {
                return Ok(p1.clone());
            }
            if second {
                return Ok(p2.clone());
            }
            if self.g_is_gt(&dist(cur, p1)?, &dist(cur, p2)?)? {
                return Ok(p2.clone());
            }
            Ok(p1.clone())
        };
        let mut e1_next = pick(&e1_ymax, &con1, true)?;
        let mut e2_next = pick(&e2_ymin, &con2, false)?;
        let evalf = |e: &Expr| self.gevalf(e, 15);
        let advance = |cons: &Connections, cur: &mut Expr, next: &mut Expr| {
            let n = get(cons, next);
            let new_next = if n[0] != *cur {
                n[0].clone()
            } else {
                n[1].clone()
            };
            *cur = next.clone();
            *next = new_next;
        };
        // SymPy tests `(e1_angle < e2_angle) is True` and `(e1_angle >
        // e2_angle) is True`: a SymPy Boolean is never Python's `True`, so
        // each step advances both polygons (its last branch), and the
        // support line and its angles are never used.
        loop {
            let s1 = self.segment(&e1_current, &e1_next)?;
            let s2 = self.segment(&e2_current, &e2_next)?;
            let m1 = self.linear_distance(&s1, &GArg::Expr(e2_next.clone()))?;
            let m2 = self.linear_distance(&s2, &GArg::Expr(e1_next.clone()))?;
            let d = self.gmin(&[m1, m2])?;
            if self.g_is_lt(&evalf(&d)?, &evalf(&min_dist)?)? {
                min_dist = d;
            }
            advance(&con1, &mut e1_current, &mut e1_next);
            advance(&con2, &mut e2_current, &mut e2_next);
            if e1_current == e1_ymax && e2_current == e2_ymin {
                break;
            }
        }
        Ok(min_dist)
    }
}
