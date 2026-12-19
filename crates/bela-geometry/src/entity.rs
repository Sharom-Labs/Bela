//! What all entities share (`sympy/geometry/entity.py`): rebuilding from
//! arguments, the transformations, `reflect`, `encloses`, substitution and
//! evaluation, and the transformation matrices.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{GArg, GeomClass, class, is_geom, is_point, not_implemented};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::matrix_data::Matrix;

use GeomClass as G;

fn args_of(v: &[Expr]) -> Vec<GArg> {
    v.iter().cloned().map(GArg::Expr).collect()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EntityContext {
    /// `type(e)(*args)`: the class's constructor (which may evaluate).
    fn geom_rebuild(&self, g: GeomClass, args: Vec<Expr>) -> Result<Expr>;
    /// `e.rotate(angle, pt)`.
    fn entity_rotate(&self, e: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr>;
    /// `e.scale(x, y, pt)`.
    fn entity_scale(&self, e: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr>;
    /// `e.translate(x, y)`.
    fn entity_translate(&self, e: &Expr, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `e.reflect(line)`.
    fn entity_reflect(&self, e: &Expr, line: &Expr) -> Result<Expr>;
    /// `e.encloses_point(p)`.
    fn entity_encloses_point(&self, e: &Expr, p: &GArg) -> Result<Option<bool>>;
    /// `e.encloses(o)`.
    fn entity_encloses(&self, e: &Expr, o: &Expr) -> Result<bool>;
    /// `e.length`.
    fn entity_length(&self, e: &Expr) -> Result<Expr>;
    /// `GeometryEntity._eval_subs(old, new)` (and `Curve._eval_subs`):
    /// `None` to substitute as usual.
    fn geom_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>>;
    /// `e.evalf(n)` of an entity (`_eval_evalf`).
    fn geom_evalf(&self, e: &Expr, dps: i64) -> Result<Expr>;
    /// `GeometryEntity.__cmp__(self, other)`.
    fn geom_cmp(&self, a: &Expr, b: &Expr) -> i64;
    /// `translate(x, y)`: the 3x3 matrix translating a 2-D point.
    fn geom_translate_matrix(&self, x: &Expr, y: &Expr) -> Matrix;
    /// `scale(x, y, pt)`: the 3x3 matrix scaling a 2-D point.
    fn geom_scale_matrix(&self, x: &Expr, y: &Expr, pt: &GArg) -> Result<Matrix>;
    /// `rotate(th)`: the 3x3 matrix rotating a 2-D point about the origin.
    fn geom_rotate_matrix(&self, th: &Expr) -> Result<Matrix>;
}

impl EntityContext for crate::Context {
    fn geom_rebuild(&self, g: GeomClass, args: Vec<Expr>) -> Result<Expr> {
        let a = args_of(&args);
        let arg = |i: usize| a.get(i).cloned().unwrap_or(GArg::None);
        match g {
            G::GeometryEntity => Ok(self.geom(g, args)),
            G::Point => self.gpoint_new(&a, &Default::default()),
            G::Point2D => self.gpoint_new(&a, &super::point::PointKw::dim(2)),
            G::Point3D => self.gpoint_new(&a, &super::point::PointKw::dim(3)),
            G::Line => self.line_new(&a, &[]),
            G::Ray => self.ray_new(&arg(0), &arg(1), &[]),
            G::Segment => self.segment_new(&arg(0), &arg(1)),
            G::Line2D | G::Ray2D | G::Segment2D | G::Line3D | G::Ray3D | G::Segment3D => {
                self.linear_of_class(g, &args[0], &args[1])
            }
            G::LinearEntity | G::LinearEntity2D | G::LinearEntity3D => {
                self.linear_raw(g, &args[0], &args[1])
            }
            G::Ellipse => self.ellipse_new(&arg(0), &arg(1), &arg(2), &arg(3)),
            G::Circle => self.circle_new(&a, &[]),
            G::Polygon => self.polygon_new(&a, &[]),
            G::Triangle => self.triangle_new(&a, &[]),
            G::RegularPolygon => self.regular_polygon_new(&a, &[]),
            G::Curve => self.curve_new(&arg(0), &arg(1)),
            G::Parabola => self.parabola_new(&arg(0), &arg(1)),
            G::Plane => self.plane_new(&arg(0), &arg(1), &arg(2), &[]),
        }
    }
    fn entity_rotate(&self, e: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr> {
        match class(e).expect("entity") {
            G::Point2D => self.point2d_rotate(e, angle, pt),
            G::Ellipse | G::Circle => self.ellipse_rotate(e, angle, pt),
            G::RegularPolygon => self.regular_rotate(e, angle, pt),
            G::Curve => self.curve_rotate(e, angle, pt),
            _ => self.entity_rotate_args(e, angle, pt),
        }
    }
    fn entity_scale(&self, e: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr> {
        match class(e).expect("entity") {
            G::Point2D => self.point2d_scale(e, x, y, pt),
            G::Point3D => self.point3d_scale(e, [x, y, &self.one()], pt),
            G::Ellipse | G::Circle => self.ellipse_scale(e, x, y, pt),
            G::RegularPolygon => self.regular_scale(e, x, y, pt),
            G::Curve => self.curve_scale(e, x, y, pt),
            g => {
                if pt.truthy() {
                    return self.scale_about(e, x, y, pt);
                }
                let args = e
                    .args()
                    .iter()
                    .map(|a| {
                        if is_geom(a) {
                            self.entity_scale(a, x, y, &GArg::None)
                        } else {
                            Err(Error::Attribute(format!(
                                "'{}' object has no attribute 'scale'",
                                crate::order::class_name(a)
                            )))
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                self.geom_rebuild(g, args)
            }
        }
    }
    fn entity_translate(&self, e: &Expr, x: &Expr, y: &Expr) -> Result<Expr> {
        match class(e).expect("entity") {
            G::Point2D => self.point2d_translate(e, x, y),
            G::Point3D => self.point3d_translate(e, [x, y, &self.zero()]),
            G::Curve => self.curve_translate(e, x, y),
            g => {
                let args = e
                    .args()
                    .iter()
                    .map(|a| {
                        if is_geom(a) {
                            self.entity_translate(a, x, y)
                        } else {
                            Ok(a.clone())
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                self.geom_rebuild(g, args)
            }
        }
    }
    fn entity_reflect(&self, e: &Expr, line: &Expr) -> Result<Expr> {
        match class(e) {
            Some(G::Ellipse | G::Circle) => return self.ellipse_reflect(e, line),
            Some(G::RegularPolygon) => return self.regular_reflect(e, line),
            _ => {}
        }
        let slope = self.linear_slope(line)?;
        let lp = &line.args()[0];
        let points = self.point_atoms(e);
        let reps: Vec<(Expr, Expr)> = if crate::assume::facts(&slope).zero() == Some(true) {
            let v = lp.args()[1].clone();
            if !super::py_truthy(&v) {
                return self.entity_scale(e, &self.one(), &self.integer(-1), &GArg::None);
            }
            points
                .iter()
                .map(|p| {
                    let dy = self.mul([self.integer(2), self.sub(&v, &p.args()[1])?])?;
                    Ok((p.clone(), self.entity_translate(p, &self.zero(), &dy)?))
                })
                .collect::<Result<_>>()?
        } else if slope == self.ginf() {
            let v = lp.args()[0].clone();
            if !super::py_truthy(&v) {
                return self.entity_scale(e, &self.integer(-1), &self.one(), &GArg::None);
            }
            points
                .iter()
                .map(|p| {
                    let dx = self.mul([self.integer(2), self.sub(&v, &p.args()[0])?])?;
                    Ok((p.clone(), self.entity_translate(p, &dx, &self.zero())?))
                })
                .collect::<Result<_>>()?
        } else {
            let a = self.func(Func::Atan, std::slice::from_ref(&slope))?;
            let c = self.line_coefficients(line)?;
            let d = self.neg(&self.div(&c[2], &c[1])?)?;
            let x = self.plain_dummy("entity_dummy");
            let y = self.plain_dummy("entity_dummy");
            let o = self.pt_ints(&[0, 0])?;
            let og = GArg::Expr(o);
            let z = self.zero();
            let mut xf = self.pt(vec![x.clone(), y.clone()])?;
            xf = self.point2d_translate(&xf, &z, &self.neg(&d)?)?;
            xf = self.point2d_rotate(&xf, &self.neg(&a)?, &og)?;
            xf = self.point2d_scale(&xf, &self.one(), &self.integer(-1), &GArg::None)?;
            xf = self.point2d_rotate(&xf, &a, &og)?;
            xf = self.point2d_translate(&xf, &z, &d)?;
            points
                .iter()
                .map(|p| {
                    let r = self.gxreplace(
                        &xf,
                        &[
                            (x.clone(), p.args()[0].clone()),
                            (y.clone(), p.args()[1].clone()),
                        ],
                    )?;
                    Ok((p.clone(), r))
                })
                .collect::<Result<_>>()?
        };
        self.gxreplace(e, &reps)
    }
    fn entity_encloses_point(&self, e: &Expr, p: &GArg) -> Result<Option<bool>> {
        match class(e).expect("entity") {
            G::Ellipse | G::Circle => self.ellipse_encloses_point(e, p),
            G::Polygon | G::Triangle | G::RegularPolygon => self.polygon_encloses_point(e, p),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'encloses_point'",
                crate::order::class_name(e)
            ))),
        }
    }
    fn entity_encloses(&self, e: &Expr, o: &Expr) -> Result<bool> {
        let enc = |p: &Expr| -> Result<bool> {
            Ok(self.entity_encloses_point(e, &GArg::Expr(p.clone()))? == Some(true))
        };
        // A segment with interior endpoints can still touch or cross a
        // concave boundary. With no boundary intersection, the segment
        // stays in the same interior component as its endpoints.
        let polygon_outer = class(e).is_some_and(GeomClass::is_polygon);
        let boundary_disjoint = || -> Result<bool> {
            Ok(!polygon_outer
                || self
                    .polygon_intersection(e, &GArg::Expr(o.clone()))?
                    .is_empty())
        };
        match class(o) {
            Some(g) if g.is_point() => enc(o),
            Some(g) if g.is_segment() => {
                if !enc(&o.args()[0])? || !enc(&o.args()[1])? {
                    return Ok(false);
                }
                boundary_disjoint()
            }
            Some(g) if g.is_ray() || g.is_line() => Ok(false),
            Some(G::Ellipse | G::Circle) => {
                let c = self.ellipse_center(o);
                if !enc(&c)? {
                    return Ok(false);
                }
                let q = self.pt(vec![
                    self.add([c.args()[0].clone(), self.ellipse_hradius(o)])?,
                    c.args()[1].clone(),
                ])?;
                if !enc(&q)? {
                    return Ok(false);
                }
                Ok(self
                    .entity_intersection(e, &GArg::Expr(o.clone()))?
                    .is_empty())
            }
            Some(g) if g.is_polygon() => {
                if g == G::RegularPolygon && !enc(&o.args()[0])? {
                    return Ok(false);
                }
                for v in self.polygon_vertices(o)? {
                    if !enc(&v)? {
                        return Ok(false);
                    }
                }
                boundary_disjoint()
            }
            _ => Err(not_implemented("")),
        }
    }
    fn entity_length(&self, e: &Expr) -> Result<Expr> {
        match class(e) {
            Some(g) if g.is_point() => Ok(self.zero()),
            Some(g) if g.is_linear() => self.linear_length(e),
            Some(G::RegularPolygon) => self.regular_length(e),
            Some(G::Curve) => self.curve_length(e),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'length'",
                crate::order::class_name(e)
            ))),
        }
    }
    fn geom_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>> {
        let g = class(e).expect("entity");
        if g == G::Curve {
            if *old == e.args()[1].args()[0] {
                let f = e.args()[0]
                    .args()
                    .iter()
                    .map(|f| self.gsubs(f, old, new))
                    .collect::<Result<Vec<_>>>()?;
                return self.pt(f).map(Some);
            }
            return Ok(None);
        }
        let is_seq =
            |x: &Expr| is_point(x) || matches!(x.node(), Node::Compound(Compound::Tuple, _));
        if is_seq(old) || is_seq(new) {
            // Already-normalized points must descend through Basic's argument
            // substitution, not re-enter this same hook (SymPy #29044).
            if is_point(old) && is_point(new) {
                return Ok(None);
            }
            let dim = if g == G::Point3D { Some(3) } else { None };
            let old = self.as_point(old, dim)?;
            let new = self.as_point(new, dim)?;
            if old == *e {
                return Ok(Some(new));
            }
            return self.geom_subs(e, &old, &new).map(Some);
        }
        Ok(None)
    }
    fn geom_evalf(&self, e: &Expr, dps: i64) -> Result<Expr> {
        let g = class(e).expect("entity");
        let ev = |x: &Expr| -> Result<Expr> {
            if is_geom(x) {
                self.geom_evalf(x, dps)
            } else if let Node::Compound(Compound::Tuple, a) = x.node() {
                let v = a
                    .iter()
                    .map(|y| self.gevalf(y, dps))
                    .collect::<Result<Vec<_>>>()?;
                self.tuple(&v)
            } else {
                self.gevalf(x, dps)
            }
        };
        match g {
            G::Point | G::Point2D | G::Point3D => self.point_evalf(e, dps),
            G::Circle => {
                let pt = self.point_evalf(&e.args()[0], dps)?;
                let r = self.gevalf(&e.args()[1], dps)?;
                let kw = [("evaluate".to_string(), GArg::Bool(false))];
                self.circle_new(&[GArg::Expr(pt), GArg::Expr(r)], &kw)
            }
            G::RegularPolygon => self.regular_evalf(e, dps),
            G::Curve => {
                let f = e.args()[0]
                    .args()
                    .iter()
                    .map(|x| self.gevalf(x, dps))
                    .collect::<Result<Vec<_>>>()?;
                let l = e.args()[1].args();
                let lim = vec![
                    l[0].clone(),
                    self.gevalf(&l[1], dps)?,
                    self.gevalf(&l[2], dps)?,
                ];
                self.curve_new(&GArg::Expr(self.tuple(&f)?), &GArg::Expr(self.tuple(&lim)?))
            }
            G::Plane => {
                let pt = self.point_evalf(&e.args()[0], dps)?;
                let n = e.args()[1]
                    .args()
                    .iter()
                    .map(|x| self.gevalf(x, dps))
                    .collect::<Result<Vec<_>>>()?;
                let kw = [
                    ("normal_vector".to_string(), GArg::Seq(args_of(&n))),
                    ("evaluate".to_string(), GArg::Bool(false)),
                ];
                self.plane_new(&GArg::Expr(pt), &GArg::None, &GArg::None, &kw)
            }
            _ => {
                let args = e.args().iter().map(ev).collect::<Result<Vec<_>>>()?;
                self.geom_rebuild(g, args)
            }
        }
    }
    fn geom_cmp(&self, a: &Expr, b: &Expr) -> i64 {
        let n1 = crate::order::class_name(a);
        let n2 = crate::order::class_name(b);
        let c = (n1 > n2) as i64 - (n1 < n2) as i64;
        if c == 0 {
            return 0;
        }
        let (Some(i1), Some(i2)) = (
            class(a).and_then(GeomClass::ordering_index),
            class(b).and_then(GeomClass::ordering_index),
        ) else {
            return c;
        };
        (i1 > i2) as i64 - (i1 < i2) as i64
    }
    fn geom_translate_matrix(&self, x: &Expr, y: &Expr) -> Matrix {
        let mut m = Matrix::eye(self, 3);
        m.set(2, 0, x.clone());
        m.set(2, 1, y.clone());
        m
    }
    fn geom_scale_matrix(&self, x: &Expr, y: &Expr, pt: &GArg) -> Result<Matrix> {
        let mut m = Matrix::eye(self, 3);
        m.set(0, 0, x.clone());
        m.set(1, 1, y.clone());
        if pt.truthy() {
            let pt = self.to_point(pt, Some(2))?;
            let neg = self.point_neg(&pt)?;
            let tr1 = self.geom_translate_matrix(&neg.args()[0], &neg.args()[1]);
            let tr2 = self.geom_translate_matrix(&pt.args()[0], &pt.args()[1]);
            return Ok(self.matrix_mul(&self.matrix_mul(&tr1, &m), &tr2));
        }
        Ok(m)
    }
    fn geom_rotate_matrix(&self, th: &Expr) -> Result<Matrix> {
        let s = self.func(Func::Sin, std::slice::from_ref(th))?;
        let c = self.func(Func::Cos, std::slice::from_ref(th))?;
        let mut m = self.matrix_scalar_mul(&Matrix::eye(self, 3), &c, false);
        m.set(0, 1, s.clone());
        m.set(1, 0, self.neg(&s)?);
        m.set(2, 2, self.one());
        Ok(m)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait EntityContextInternal {
    /// `GeometryEntity.rotate`: the entity arguments rotated.
    fn entity_rotate_args(&self, e: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr>;
    /// `e.translate(*(-pt).args).scale(x, y).translate(*pt.args)`.
    fn scale_about(&self, e: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr>;
    /// `e.atoms(Point)`.
    fn point_atoms(&self, e: &Expr) -> Vec<Expr>;
    /// `e._subs(old, new)` for an entity.
    fn geom_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr>;
}

impl EntityContextInternal for crate::Context {
    fn entity_rotate_args(&self, e: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr> {
        let args = e
            .args()
            .iter()
            .map(|a| {
                if is_geom(a) {
                    self.entity_rotate(a, angle, pt)
                } else {
                    Ok(a.clone())
                }
            })
            .collect::<Result<Vec<_>>>()?;
        self.geom_rebuild(class(e).expect("entity"), args)
    }
    fn scale_about(&self, e: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr> {
        let pt = self.to_point(pt, Some(2))?;
        let neg = self.point_neg(&pt)?;
        let t = self.entity_translate(e, &neg.args()[0], &neg.args()[1])?;
        let s = self.entity_scale(&t, x, y, &GArg::None)?;
        self.entity_translate(&s, &pt.args()[0], &pt.args()[1])
    }
    fn point_atoms(&self, e: &Expr) -> Vec<Expr> {
        let mut v: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(e))
            .into_iter()
            .filter(is_point)
            .collect();
        v = super::point::uniq(v);
        v
    }
    fn geom_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.gsubs(e, old, new)
    }
}
