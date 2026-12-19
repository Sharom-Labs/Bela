//! `RegularPolygon(center, radius, n, rot)`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::{GArg, GeomClass, Kw, geometry_error, type_error, value_error};
use super::point_kw;
use crate::error::Result;
use crate::expr::{Expr, Func, Node};

use GeomClass as G;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolygonRegularContext {
    /// `RegularPolygon(c, r, n, rot=0, **kwargs)`.
    fn regular_polygon_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr>;
    /// `rp.vertices`.
    fn regular_vertices(&self, p: &Expr) -> Result<Vec<Expr>>;
    /// `rp.length`: the side length.
    fn regular_length(&self, p: &Expr) -> Result<Expr>;
    /// `rp.area`.
    fn regular_area(&self, p: &Expr) -> Result<Expr>;
    /// `rp.apothem` (`inradius`).
    fn regular_apothem(&self, p: &Expr) -> Result<Expr>;
    fn regular_interior_angle(&self, p: &Expr) -> Result<Expr>;
    fn regular_exterior_angle(&self, p: &Expr) -> Result<Expr>;
    fn regular_circumcircle(&self, p: &Expr) -> Result<Expr>;
    fn regular_incircle(&self, p: &Expr) -> Result<Expr>;
    /// `rp.encloses_point(p)`.
    fn regular_encloses_point(&self, p: &Expr, q: &GArg) -> Result<Option<bool>>;
    /// `rp.rotate(angle, pt)`.
    fn regular_rotate(&self, p: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr>;
    /// `rp.scale(x, y, pt)`.
    fn regular_scale(&self, p: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr>;
    /// `rp.reflect(line)`.
    fn regular_reflect(&self, p: &Expr, line: &Expr) -> Result<Expr>;
}

impl PolygonRegularContext for crate::Context {
    fn regular_polygon_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr> {
        let named = |i: usize, name: &str| -> Option<GArg> {
            args.get(i)
                .cloned()
                .or_else(|| super::super::kwarg(kw, name).cloned())
        };
        let (Some(c), Some(r), Some(n)) = (named(0, "c"), named(1, "r"), named(2, "n")) else {
            return Err(type_error(
                "RegularPolygon.__new__() missing required positional arguments",
            ));
        };
        let rot = named(3, "rot").unwrap_or(GArg::Expr(self.zero()));
        let rest: Vec<(String, GArg)> = kw
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "c" | "r" | "n" | "rot"))
            .cloned()
            .collect();
        let r = self.sympify_arg(&r)?;
        let n = self.sympify_arg(&n)?;
        let rot = self.sympify_arg(&rot)?;
        let c = self.gpoint_new(std::slice::from_ref(&c), &point_kw(&rest))?;
        if !crate::build::logic::is_expr(&r) || super::super::is_geom(&r) {
            return Err(geometry_error(format!(
                "r must be an Expr object, not {}",
                crate::display::to_str(&r)
            )));
        }
        if let Node::Number(num) = n.node() {
            if !matches!(num, crate::Number::Integer(_)) {
                let ok = num.to_f64().fract() == 0.0 && !matches!(num, crate::Number::Rational(_));
                if !ok {
                    return Err(value_error(format!(
                        "{} is not an integer",
                        crate::display::to_str(&n)
                    )));
                }
            }
            if self.g_is_lt(&n, &self.integer(3))? {
                return Err(geometry_error(format!(
                    "n must be a >= 3, not {}",
                    crate::display::to_str(&n)
                )));
            }
        }
        let rot = self.regular_normal_rot(&rot, &n)?;
        Ok(self.geom(G::RegularPolygon, vec![c, r, n, rot]))
    }
    fn regular_vertices(&self, p: &Expr) -> Result<Vec<Expr>> {
        let (c, r, n, rot) = Self::rp(p);
        let r = self.gabs(r)?;
        let v = self.div(&self.mul([self.integer(2), self.gpi()])?, n)?;
        let count = n
            .as_number()
            .and_then(|x| x.to_f64().to_string().parse::<f64>().ok())
            .map(|f| f as i64)
            .ok_or_else(|| type_error("'Symbol' object cannot be interpreted as an integer"))?;
        (0..count)
            .map(|k| {
                let a = self.add([self.mul([self.integer(k), v.clone()])?, rot.clone()])?;
                let cos = self.func(Func::Cos, std::slice::from_ref(&a))?;
                let sin = self.func(Func::Sin, std::slice::from_ref(&a))?;
                self.pt(vec![
                    self.add([c.args()[0].clone(), self.mul([r.clone(), cos])?])?,
                    self.add([c.args()[1].clone(), self.mul([r.clone(), sin])?])?,
                ])
            })
            .collect()
    }
    fn regular_length(&self, p: &Expr) -> Result<Expr> {
        let (_, r, n, _) = Self::rp(p);
        let s = self.func(Func::Sin, &[self.div(&self.gpi(), n)?])?;
        self.mul([self.mul([r.clone(), self.integer(2)])?, s])
    }
    fn regular_area(&self, p: &Expr) -> Result<Expr> {
        let (_, r, n, _) = Self::rp(p);
        let sign = self.func(Func::Sign, std::slice::from_ref(r))?;
        let len = self.regular_length(p)?;
        let tan = self.func(Func::Tan, &[self.div(&self.gpi(), n)?])?;
        self.div(
            &self.mul([
                self.mul([sign, n.clone()])?,
                self.pow(&len, &self.integer(2))?,
            ])?,
            &self.mul([self.integer(4), tan])?,
        )
    }
    fn regular_apothem(&self, p: &Expr) -> Result<Expr> {
        let (_, r, n, _) = Self::rp(p);
        let c = self.func(Func::Cos, &[self.div(&self.gpi(), n)?])?;
        self.mul([r.clone(), c])
    }
    fn regular_interior_angle(&self, p: &Expr) -> Result<Expr> {
        let (_, _, n, _) = Self::rp(p);
        self.div(&self.mul([self.sub(n, &self.integer(2))?, self.gpi()])?, n)
    }
    fn regular_exterior_angle(&self, p: &Expr) -> Result<Expr> {
        let (_, _, n, _) = Self::rp(p);
        self.div(&self.mul([self.integer(2), self.gpi()])?, n)
    }
    fn regular_circumcircle(&self, p: &Expr) -> Result<Expr> {
        let (c, r, _, _) = Self::rp(p);
        self.circle2(c, r)
    }
    fn regular_incircle(&self, p: &Expr) -> Result<Expr> {
        let (c, _, _, _) = Self::rp(p);
        self.circle2(c, &self.regular_apothem(p)?)
    }
    fn regular_encloses_point(&self, p: &Expr, q: &GArg) -> Result<Option<bool>> {
        let (c, r, _, _) = Self::rp(p);
        let seg = self.segment_new(&GArg::Expr(c.clone()), q)?;
        let d = self.entity_length(&seg)?;
        if self.g_is_ge(&d, r)? {
            return Ok(Some(false));
        }
        if self.g_is_lt(&d, &self.regular_apothem(p)?)? {
            return Ok(Some(true));
        }
        let poly = self.geom(G::Polygon, self.regular_vertices(p)?);
        let q = self.to_point(q, Some(2))?;
        self.polygon_encloses_point_plain(&poly, &q)
    }
    fn regular_rotate(&self, p: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr> {
        let (c, r, n, rot) = Self::rp(p);
        let new_rot = self.add([rot.clone(), angle.clone()])?;
        let c2 = self.point2d_rotate(c, angle, pt)?;
        // GeometryEntity.rotate rebuilds with the rotated center and the
        // advanced rotation (not renormalized: it is set after `__new__`).
        let rot = self.regular_normal_rot(&new_rot, n)?;
        let _ = rot;
        self.regular(&c2, r, n, &new_rot)
    }
    fn regular_scale(&self, p: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr> {
        if pt.truthy() {
            return self.scale_about(p, x, y, pt);
        }
        if x != y {
            let poly = self.polygon(&self.regular_vertices(p)?)?;
            return self.entity_scale(&poly, x, y, &GArg::None);
        }
        let (c, r, n, rot) = Self::rp(p);
        self.regular(c, &self.mul([r.clone(), x.clone()])?, n, rot)
    }
    fn regular_reflect(&self, p: &Expr, line: &Expr) -> Result<Expr> {
        let (c, r, n, rot) = Self::rp(p);
        let v = self.regular_vertices(p)?[0].clone();
        let d = self.psub(&v, c)?;
        let cc = self.entity_reflect(c, line)?;
        let vv = self.entity_reflect(&v, line)?;
        let dd = self.psub(&vv, &cc)?;
        let o = self.pt_ints(&[0, 0])?;
        let l1 = self.ray(&o, &dd)?;
        let l2 = self.ray(&o, &d)?;
        let ang = self.ray_closing_angle(&l1, &l2)?;
        let rot = self.add([rot.clone(), ang])?;
        self.regular(&cc, &self.neg(r)?, n, &rot)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolygonRegularContextInternal {
    /// `rot % (2*pi/n) if rot.is_number else rot`.
    fn regular_normal_rot(&self, rot: &Expr, n: &Expr) -> Result<Expr>;
    /// `RegularPolygon(c, r, n, rot)` of expressions.
    fn regular(&self, c: &Expr, r: &Expr, n: &Expr, rot: &Expr) -> Result<Expr>;
    fn rp(p: &Expr) -> (&Expr, &Expr, &Expr, &Expr);
    /// `Polygon.encloses_point` of the vertices of a regular polygon.
    fn polygon_encloses_point_plain(&self, poly: &Expr, q: &Expr) -> Result<Option<bool>>;
    /// `rp._eval_evalf(prec)`.
    fn regular_evalf(&self, p: &Expr, dps: i64) -> Result<Expr>;
}

impl PolygonRegularContextInternal for crate::Context {
    fn regular_normal_rot(&self, rot: &Expr, n: &Expr) -> Result<Expr> {
        if crate::assume::is_number(rot) {
            let period = self.div(&self.mul([self.integer(2), self.gpi()])?, n)?;
            return self.func(Func::Mod, &[rot.clone(), period]);
        }
        Ok(rot.clone())
    }
    fn regular(&self, c: &Expr, r: &Expr, n: &Expr, rot: &Expr) -> Result<Expr> {
        self.regular_polygon_new(&[c, r, n, rot].map(|e| GArg::Expr(e.clone())), &[])
    }
    fn rp(p: &Expr) -> (&Expr, &Expr, &Expr, &Expr) {
        let a = p.args();
        (&a[0], &a[1], &a[2], &a[3])
    }
    fn polygon_encloses_point_plain(&self, poly: &Expr, q: &Expr) -> Result<Option<bool>> {
        self.polygon_encloses_point(poly, &GArg::Expr(q.clone()))
    }
    fn regular_evalf(&self, p: &Expr, dps: i64) -> Result<Expr> {
        let (c, r, n, a) = Self::rp(p);
        let c = self.point_evalf(c, dps)?;
        let r = self.gevalf(r, dps)?;
        let a = self.gevalf(a, dps)?;
        self.regular(&c, &r, n, &a)
    }
}
