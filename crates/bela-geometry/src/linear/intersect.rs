//! `LinearEntity.intersection` and `projection`, and the set intersection
//! of geometric entities (`intersection_sets(GeometrySet, Set)`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::ReduceContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_solvers::prelude::SolveContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use super::super::{GArg, GeomClass, class, geometry_error, is_point};
use super::pts;
use crate::error::Result;
use crate::expr::{Expr, Node};
use crate::matrix_data::Matrix;
use crate::matrix_data::ZeroTest;
use bela_matrix::NativeElimination;
use bela_solvers::solve::SolveFlags;
use bela_solvers::solve::SolveOutput;
use bela_solvers::solve::sol_get;

/// Whether `e` contains a `Float`.
pub(crate) fn has_float(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Number(crate::Number::Float(_))))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LinearIntersectContext {
    /// `l.intersection(other)`.
    fn linear_intersection(&self, l: &Expr, other: &GArg) -> Result<Vec<Expr>>;
    /// `l.projection(other)`.
    fn linear_projection(&self, l: &Expr, other: &GArg) -> Result<Expr>;
    /// `Intersection(a, b)` of two geometric entities:
    /// `intersection_sets(GeometrySet, Set)`, the points in a `FiniteSet`.
    fn geom_set_intersection(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `LinearEntity.are_concurrent(*lines)`.
    fn linear_are_concurrent(&self, lines: &[Expr]) -> Result<bool>;
}

impl LinearIntersectContext for crate::Context {
    fn linear_intersection(&self, l: &Expr, other: &GArg) -> Result<Vec<Expr>> {
        let other = self.entity_or_point(l, other)?;
        if is_point(&other) {
            if self.linear_contains(l, &GArg::Expr(other.clone()))? {
                return Ok(vec![other]);
            }
            return Ok(vec![]);
        }
        let Some(og) = class(&other).filter(|g| g.is_linear()) else {
            return self.entity_intersection(&other, &GArg::Expr(l.clone()));
        };
        let g = class(l).expect("linear");
        let (p1, p2) = pts(l);
        let (q1, q2) = pts(&other);
        let all = self.normalize_dimension(
            &[p1.clone(), p2.clone(), q1.clone(), q2.clone()],
            None,
            None,
        )?;
        let rank = self.affine_rank(&all)?;
        if rank == 1 {
            if g.is_line() {
                return Ok(vec![other]);
            }
            if og.is_line() {
                return Ok(vec![l.clone()]);
            }
            return match (g.is_ray(), og.is_ray()) {
                (true, true) => self.intersect_parallel_rays(l, &other),
                (true, false) => self.intersect_parallel_ray_and_segment(l, &other),
                (false, true) => self.intersect_parallel_ray_and_segment(&other, l),
                (false, false) => self.intersect_parallel_segments(l, &other),
            };
        }
        if rank != 2 {
            return Ok(vec![]);
        }
        let l1 = self.line(&all[0], &all[1])?;
        let l2 = self.line(&all[2], &all[3])?;
        let d1 = self.linear_direction(&l1)?;
        let d2 = self.linear_direction(&l2)?;
        if self.point_is_scalar_multiple(&d1, &GArg::Expr(d2.clone()))? {
            return Ok(vec![]);
        }
        let n = d1.args().len();
        let nd2 = self.point_neg(&d2)?;
        let v = self.psub(&l2.args()[0], &l1.args()[0])?;
        let mut data = Vec::with_capacity(3 * n);
        for i in 0..n {
            data.push(d1.args()[i].clone());
            data.push(nd2.args()[i].clone());
            data.push(v.args()[i].clone());
        }
        let m = Matrix::new(n, 3, data);
        let (rref, pivots) = self
            .matrix_rref_with(
                &m,
                true,
                &mut NativeElimination {
                    context: self,
                    zero: ZeroTest::IsZero,
                },
            )
            .map_err(crate::Error::from)?;
        if pivots.len() != 2 {
            let mm = Matrix::new(
                n,
                2,
                (0..n)
                    .flat_map(|i| [m.get(i, 0).clone(), m.get(i, 1).clone()])
                    .collect(),
            );
            let vv = Matrix::new(n, 1, v.args().to_vec());
            return Err(geometry_error(format!(
                "Failed when solving Mx=b when M={} and b={}",
                self.gmatrix_str(&mm),
                self.gmatrix_str(&vv)
            )));
        }
        let coeff = rref.get(0, 2).clone();
        let hit = self.padd(&self.point_mul(&d1, &coeff)?, p1)?;
        if g.is_line() && og.is_line() {
            return Ok(vec![hit]);
        }
        let h = GArg::Expr(hit.clone());
        if (g.is_line() || self.linear_contains(l, &h)?) && self.linear_contains(&other, &h)? {
            return Ok(vec![hit]);
        }
        if !has_float(l) && !has_float(&other) {
            return Ok(vec![]);
        }
        let t = self.plain_dummy("line_dummy");
        let u = self.plain_dummy("line_dummy");
        let a = self.linear_point_at(l, &t)?;
        let b = self.linear_point_at(&other, &u)?;
        let diff = self.psub(&a, &b)?;
        let flags = SolveFlags {
            dict: true,
            ..SolveFlags::default()
        };
        let sols = self
            .solve(
                diff.args().to_vec(),
                false,
                vec![t.clone(), u.clone()],
                true,
                flags,
            )
            .map_err(crate::unsolved)?;
        let sol = match sols {
            SolveOutput::Dicts(v) if !v.is_empty() => v[0].clone(),
            _ => return Err(crate::Error::Index("list index out of range".into())),
        };
        let ok = |p: &Expr, cls: GeomClass| -> bool {
            if cls.is_line() {
                return true;
            }
            let nonneg = crate::assume::facts(p).nonnegative() == Some(true);
            if cls.is_ray() {
                return nonneg;
            }
            nonneg
                && self
                    .sub(&self.one(), p)
                    .is_ok_and(|q| crate::assume::facts(&q).nonnegative() == Some(true))
        };
        if ok(&sol_get(&sol, &t), g) && ok(&sol_get(&sol, &u), og) {
            return Ok(vec![hit]);
        }
        Ok(vec![])
    }
    fn linear_projection(&self, l: &Expr, other: &GArg) -> Result<Expr> {
        let other = self.entity_or_point(l, other)?;
        if is_point(&other) {
            return self.linear_projection_point(l, &other);
        }
        if let Some(og) = class(&other).filter(|g| g.is_linear()) {
            let p1 = self.linear_projection_point(l, &other.args()[0])?;
            let p2 = self.linear_projection_point(l, &other.args()[1])?;
            if p1 == p2 {
                return Ok(p1);
            }
            let projected = self.linear_of_class(og, &p1, &p2)?;
            let projected = self.geom_set_intersection(l, &projected)?;
            if let Some(v) = self.finite_elements(&projected) {
                if v.is_empty() {
                    return Ok(projected);
                }
                if v.len() == 1 {
                    return Ok(v[0].clone());
                }
            }
            if class(&projected).is_some_and(GeomClass::is_linear) {
                let d = self.linear_direction(&projected)?;
                if self.g_is_lt(&self.pdot(&self.linear_direction(l)?, &d)?, &self.zero())? {
                    let pg = class(&projected).expect("linear");
                    return self.linear_of_class(pg, &projected.args()[1], &projected.args()[0]);
                }
            }
            return Ok(projected);
        }
        Err(geometry_error(format!(
            "Do not know how to project {} onto {}",
            crate::display::to_str(&other),
            crate::display::to_str(l)
        )))
    }
    fn geom_set_intersection(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let inter = self.entity_intersection(a, &GArg::Expr(b.clone()))?;
        self.points_to_set(inter)
    }
    fn linear_are_concurrent(&self, lines: &[Expr]) -> Result<bool> {
        // `Intersection(*lines)` takes sets only (was a panic).
        if lines
            .iter()
            .any(|l| !super::super::is_geom(l) && bela_core::set_node::set_kind(l).is_none())
        {
            return Err(crate::Error::Type(
                "Input args to Union must be Sets".into(),
            ));
        }
        if lines.len() < 2 {
            return Ok(false);
        }
        let mut cur = self.geom_set_intersection(&lines[0], &lines[1])?;
        for l in &lines[2..] {
            cur = match self.finite_elements(&cur) {
                Some(v) => {
                    let mut keep = vec![];
                    for p in v {
                        if self.entity_contains(l, &GArg::Expr(p.clone()))? == Some(true) {
                            keep.push(p);
                        }
                    }
                    self.finite_set(keep, true)?
                }
                None if super::super::is_geom(&cur) => self.geom_set_intersection(&cur, l)?,
                None => return Ok(false),
            };
        }
        Ok(self.finite_elements(&cur).is_some_and(|v| v.len() == 1))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LinearIntersectContextInternal {
    /// `str(Matrix)`.
    fn gmatrix_str(&self, m: &Matrix) -> String;
    fn intersect_parallel_rays(&self, r1: &Expr, r2: &Expr) -> Result<Vec<Expr>>;
    fn intersect_parallel_ray_and_segment(&self, ray: &Expr, seg: &Expr) -> Result<Vec<Expr>>;
    fn intersect_parallel_segments(&self, a: &Expr, b: &Expr) -> Result<Vec<Expr>>;
    /// `Point.project(p - p1, direction) + p1`.
    fn linear_projection_point(&self, l: &Expr, p: &Expr) -> Result<Expr>;
}

impl LinearIntersectContextInternal for crate::Context {
    fn gmatrix_str(&self, m: &Matrix) -> String {
        self.matrix_str(m)
    }
    fn intersect_parallel_rays(&self, r1: &Expr, r2: &Expr) -> Result<Vec<Expr>> {
        let d1 = self.linear_direction(r1)?;
        let d2 = self.linear_direction(r2)?;
        let q1 = &r2.args()[0];
        if self.g_is_gt(&self.pdot(&d1, &d2)?, &self.zero())? {
            return Ok(vec![if self.span_test(r1, q1)? >= 0 {
                r2.clone()
            } else {
                r1.clone()
            }]);
        }
        let st = self.span_test(r1, q1)?;
        if st < 0 {
            return Ok(vec![]);
        }
        if st == 0 {
            return Ok(vec![q1.clone()]);
        }
        Ok(vec![self.segment(&r1.args()[0], q1)?])
    }
    fn intersect_parallel_ray_and_segment(&self, ray: &Expr, seg: &Expr) -> Result<Vec<Expr>> {
        let (s1, s2) = pts(seg);
        let st1 = self.span_test(ray, s1)?;
        let st2 = self.span_test(ray, s2)?;
        if st1 < 0 && st2 < 0 {
            return Ok(vec![]);
        }
        if st1 >= 0 && st2 >= 0 {
            return Ok(vec![seg.clone()]);
        }
        if st1 >= 0 {
            return Ok(vec![self.segment(&ray.args()[0], s1)?]);
        }
        Ok(vec![self.segment(&ray.args()[0], s2)?])
    }
    fn intersect_parallel_segments(&self, a: &Expr, b: &Expr) -> Result<Vec<Expr>> {
        if self.linear_contains(a, &GArg::Expr(b.clone()))? {
            return Ok(vec![b.clone()]);
        }
        if self.linear_contains(b, &GArg::Expr(a.clone()))? {
            return Ok(vec![a.clone()]);
        }
        let (mut s1, mut s2) = (a.clone(), b.clone());
        let d1 = self.linear_direction(&s1)?;
        let d2 = self.linear_direction(&s2)?;
        if self.g_is_lt(&self.pdot(&d1, &d2)?, &self.zero())? {
            s2 = self.segment(&s2.args()[1], &s2.args()[0])?;
        }
        if self.span_test(&s1, &s2.args()[0])? < 0 {
            std::mem::swap(&mut s1, &mut s2);
        }
        if self.span_test(&s2, &s1.args()[1])? < 0 {
            return Ok(vec![]);
        }
        Ok(vec![self.segment(&s2.args()[0], &s1.args()[1])?])
    }
    fn linear_projection_point(&self, l: &Expr, p: &Expr) -> Result<Expr> {
        let p1 = &l.args()[0];
        let v = self.project(&self.psub(p, p1)?, &self.linear_direction(l)?)?;
        self.padd(&v, p1)
    }
}
