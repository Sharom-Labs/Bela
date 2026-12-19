//! The integrals over the facets of a polytope (Chin et al., Eq. 10):
//! `integration_reduction`, `integration_reduction_dynamic`,
//! `left_integral2D`, `left_integral3D`, `polygon_integrate`,
//! `lineseg_integrate` and `distance_to_side`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
// SymPy's signatures pass some arguments through the recursion unused.
#![allow(clippy::only_used_in_recursion)]
#[allow(unused_imports)]
use crate::prelude::*;

use super::pyval::Pv;
use crate::error::Result;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntpolyReductionContext {
    /// `integration_reduction(facets, index, a, b, expr, dims, degree)`:
    /// the integral of `expr` over the facet `facets[index]` of a polygon.
    #[allow(clippy::too_many_arguments)]
    fn ip_integration_reduction(
        &self,
        facets: &Pv,
        index: &Pv,
        a: &Pv,
        b: &Pv,
        expr: &Pv,
        dims: &Pv,
        degree: &Pv,
    ) -> Result<Pv>;
    /// `left_integral2D(m, index, facets, x0, expr, gens)`: `expr` at the
    /// intersections of the facet with its neighbours, times their
    /// distances from `x0`.
    fn ip_left_integral2d(
        &self,
        m: usize,
        index: &Pv,
        facets: &Pv,
        x0: &Pv,
        expr: &Pv,
        gens: &Pv,
    ) -> Result<Pv>;
    /// `integration_reduction_dynamic(...)`: `integration_reduction` with
    /// the integrals of the lower monomials taken from `monomial_values`.
    #[allow(clippy::too_many_arguments)]
    fn ip_integration_reduction_dynamic(
        &self,
        facets: &Pv,
        index: &Pv,
        _a: &Pv,
        _b: &Pv,
        expr: &Pv,
        degree: &Pv,
        dims: &Pv,
        x_index: &Pv,
        y_index: &Pv,
        max_index: &Pv,
        x0: &Pv,
        monomial_values: &Pv,
        monom_index: &Pv,
        vertices: &Pv,
        hp_param: &Pv,
    ) -> Result<Pv>;
    /// `left_integral3D(facets, index, expr, vertices, hp_param, degree)`:
    /// the integrals over the sides of a face, times their distances from
    /// its first vertex.
    fn ip_left_integral3d(
        &self,
        facets: &Pv,
        index: &Pv,
        expr: &Pv,
        vertices: &Pv,
        hp_param: &Pv,
        degree: &Pv,
    ) -> Result<Pv>;
    /// `polygon_integrate(facet, hp_param, index, facets, vertices, expr,
    /// degree)`: the integral of `expr` over a face of a 3-polytope.
    #[allow(clippy::too_many_arguments)]
    fn ip_polygon_integrate(
        &self,
        facet: &Pv,
        hp_param: &Pv,
        index: &Pv,
        facets: &Pv,
        vertices: &Pv,
        expr: &Pv,
        degree: &Pv,
    ) -> Result<Pv>;
    /// `distance_to_side(point, line_seg, A)`: the signed distance of a
    /// 3-D point from a side of the face with normal `A`.
    fn ip_distance_to_side(&self, point: &Pv, line_seg: &Pv, a: &Pv) -> Result<Pv>;
    /// `lineseg_integrate(polygon, index, line_seg, expr, degree)`: the
    /// integral of `expr` along a side.
    fn ip_lineseg_integrate(
        &self,
        polygon: &Pv,
        index: &Pv,
        line_seg: &Pv,
        expr: &Pv,
        degree: &Pv,
    ) -> Result<Pv>;
}

impl IntpolyReductionContext for crate::Context {
    #[allow(clippy::too_many_arguments)]
    fn ip_integration_reduction(
        &self,
        facets: &Pv,
        index: &Pv,
        a: &Pv,
        b: &Pv,
        expr: &Pv,
        dims: &Pv,
        degree: &Pv,
    ) -> Result<Pv> {
        let e = self.pv_sympify(expr)?;
        let expr = Pv::E(e.clone());
        if self.pv_is_zero(&expr)? {
            return Ok(expr);
        }
        let mut value = self.ip_zero();
        let facet = self.pv_get(facets, index)?;
        let x0 = self.ip_points(&facet)?.remove(0);
        let m = self.pv_len(facets)?;
        let inner_product = self.ip_gradient_dot(&e, &x0, 2)?;
        if !self.pv_eq(&inner_product, &Pv::int(0))? {
            let d1 = self.pv_sub(degree, &Pv::int(1))?;
            let r =
                self.ip_integration_reduction(facets, index, a, b, &inner_product, dims, &d1)?;
            value = self.pv_add(&value, &r)?;
        }
        let gens = Pv::Tuple(self.ip_gens(2).into_iter().map(Pv::E).collect());
        let left = self.ip_left_integral2d(m, index, facets, &x0, &expr, &gens)?;
        value = self.pv_add(&value, &left)?;
        let len = Pv::int(self.pv_len(dims)? as i64);
        let den = self.pv_sub(&self.pv_add(&len, degree)?, &Pv::int(1))?;
        self.pv_div(&value, &den)
    }
    fn ip_left_integral2d(
        &self,
        m: usize,
        index: &Pv,
        facets: &Pv,
        x0: &Pv,
        expr: &Pv,
        gens: &Pv,
    ) -> Result<Pv> {
        let mut value = self.ip_zero();
        let modm = |v: Pv| -> Result<i64> {
            // Python's `%`: the sign of the divisor.
            Ok(self.ip_as_index(&v)?.rem_euclid(m as i64))
        };
        let segment = Pv::Str("segment2D".into());
        for j in 0..m as i64 {
            let mut intersect = Pv::Tuple(vec![]);
            let prev = modm(self.pv_sub(index, &Pv::int(1))?)?;
            let next = modm(self.pv_add(index, &Pv::int(1))?)?;
            if j == prev || j == next {
                intersect = self.ip_intersection(
                    &self.pv_get(facets, index)?,
                    &self.pv_index(facets, j)?,
                    &segment,
                )?;
            }
            if self.pv_truthy(&intersect)? {
                let p = self.pv_items(&intersect)?;
                let q = self.pv_items(x0)?;
                let diff = p
                    .iter()
                    .zip(&q)
                    .map(|(a, b)| self.pv_sub(a, b))
                    .collect::<Result<Vec<_>>>()?;
                let distance_origin = self.ip_norm(&Pv::Tuple(diff))?;
                if self.ip_is_vertex(&intersect) {
                    let term = match expr {
                        Pv::E(e) if crate::build::logic::is_expr(e) => {
                            let n = if self.pv_len(gens)? == 3 { 3 } else { 2 };
                            let mut g = vec![];
                            for k in 0..n {
                                g.push(self.pv_sympify(&self.pv_index(gens, k)?)?);
                            }
                            let v = self.ip_subs_point(e, &g, &intersect)?;
                            self.pv_mul(&distance_origin, &Pv::E(v))?
                        }
                        other => self.pv_mul(&distance_origin, other)?,
                    };
                    value = self.pv_add(&value, &term)?;
                }
            }
        }
        Ok(value)
    }
    #[allow(clippy::too_many_arguments)]
    fn ip_integration_reduction_dynamic(
        &self,
        facets: &Pv,
        index: &Pv,
        _a: &Pv,
        _b: &Pv,
        expr: &Pv,
        degree: &Pv,
        dims: &Pv,
        x_index: &Pv,
        y_index: &Pv,
        max_index: &Pv,
        x0: &Pv,
        monomial_values: &Pv,
        monom_index: &Pv,
        vertices: &Pv,
        hp_param: &Pv,
    ) -> Result<Pv> {
        let (add, sub, mul) = (
            |a: &Pv, b: &Pv| self.pv_add(a, b),
            |a: &Pv, b: &Pv| self.pv_sub(a, b),
            |a: &Pv, b: &Pv| self.pv_mul(a, b),
        );
        let get = |v: &Pv, k: &Pv| self.pv_get(v, k);
        let mut value = self.ip_zero();
        let m = self.pv_len(facets)?;
        if self.pv_eq(expr, &self.ip_zero())? {
            return Ok(expr.clone());
        }
        let len = self.pv_len(dims)?;
        if len == 2 {
            if !self.pv_is_number(expr)? {
                let mv = self.pv_unpack(&get(monomial_values, monom_index)?, 4)?;
                let (x_degree, y_degree) = (&mv[1], &mv[2]);
                let x_index = if self.ip_gt0(x_degree)? {
                    sub(&add(&sub(monom_index, max_index)?, x_index)?, &Pv::int(2))?
                } else {
                    Pv::int(0)
                };
                let y_index = if self.ip_gt0(y_degree)? {
                    sub(monom_index, &Pv::int(1))?
                } else {
                    Pv::int(0)
                };
                let three = Pv::int(3);
                let x_value = get(&get(monomial_values, &x_index)?, &three)?;
                let y_value = get(&get(monomial_values, &y_index)?, &three)?;
                let t = add(
                    &mul(&mul(x_degree, &x_value)?, &self.pv_index(x0, 0)?)?,
                    &mul(&mul(y_degree, &y_value)?, &self.pv_index(x0, 1)?)?,
                )?;
                value = add(&value, &t)?;
            }
            let left = self.ip_left_integral2d(m, index, facets, x0, expr, dims)?;
            value = add(&value, &left)?;
        } else {
            let z_index = max_index;
            if !self.pv_is_number(expr)? {
                let one = Pv::int(1);
                let x_degree = y_index.clone();
                let y_degree = sub(&sub(z_index, x_index)?, y_index)?;
                let z_degree = x_index.clone();
                let seven = Pv::int(7);
                let at = |i: &Pv, j: &Pv, k: &Pv| -> Result<Pv> {
                    get(&get(&get(&get(monomial_values, i)?, j)?, k)?, &seven)
                };
                let z1 = sub(z_index, &one)?;
                let x_value = if self.ip_gt0(&x_degree)? {
                    at(&z1, &sub(y_index, &one)?, x_index)?
                } else {
                    Pv::int(0)
                };
                let y_value = if self.ip_gt0(&y_degree)? {
                    at(&z1, y_index, x_index)?
                } else {
                    Pv::int(0)
                };
                let z_value = if self.ip_gt0(&z_degree)? {
                    at(&z1, y_index, &sub(x_index, &one)?)?
                } else {
                    Pv::int(0)
                };
                let t = add(
                    &add(
                        &mul(&mul(&x_degree, &x_value)?, &self.pv_index(x0, 0)?)?,
                        &mul(&mul(&y_degree, &y_value)?, &self.pv_index(x0, 1)?)?,
                    )?,
                    &mul(&mul(&z_degree, &z_value)?, &self.pv_index(x0, 2)?)?,
                )?;
                value = add(&value, &t)?;
            }
            let left = self.ip_left_integral3d(facets, index, expr, vertices, hp_param, degree)?;
            value = add(&value, &left)?;
        }
        let den = sub(&add(&Pv::int(len as i64), degree)?, &Pv::int(1))?;
        self.pv_div(&value, &den)
    }
    fn ip_left_integral3d(
        &self,
        facets: &Pv,
        index: &Pv,
        expr: &Pv,
        vertices: &Pv,
        hp_param: &Pv,
        degree: &Pv,
    ) -> Result<Pv> {
        let mut value = self.ip_zero();
        let facet = self.pv_get(facets, index)?;
        let x0 = self.pv_get(vertices, &self.pv_index(&facet, 0)?)?;
        let normal = self.pv_index(hp_param, 0)?;
        for (i, side) in self
            .ip_face_sides(&facet, vertices)?
            .into_iter()
            .enumerate()
        {
            let dist = self.ip_distance_to_side(&x0, &side, &normal)?;
            let li = self.ip_lineseg_integrate(&facet, &Pv::int(i as i64), &side, expr, degree)?;
            value = self.pv_add(&value, &self.pv_mul(&dist, &li)?)?;
        }
        Ok(value)
    }
    #[allow(clippy::too_many_arguments)]
    fn ip_polygon_integrate(
        &self,
        facet: &Pv,
        hp_param: &Pv,
        index: &Pv,
        facets: &Pv,
        vertices: &Pv,
        expr: &Pv,
        degree: &Pv,
    ) -> Result<Pv> {
        let e = self.pv_sympify(expr)?;
        let expr = Pv::E(e.clone());
        if self.pv_is_zero(&expr)? {
            return Ok(self.ip_zero());
        }
        let mut result = self.ip_zero();
        let x0 = self.pv_get(vertices, &self.pv_index(facet, 0)?)?;
        let normal = self.pv_index(hp_param, 0)?;
        for (i, side) in self.ip_face_sides(facet, vertices)?.into_iter().enumerate() {
            let dist = self.ip_distance_to_side(&x0, &side, &normal)?;
            let li = self.ip_lineseg_integrate(facet, &Pv::int(i as i64), &side, &expr, degree)?;
            result = self.pv_add(&result, &self.pv_mul(&dist, &li)?)?;
        }
        if !self.pv_is_number(&expr)? {
            let next = self.ip_gradient_dot(&e, &x0, 3)?;
            let d1 = self.pv_sub(degree, &Pv::int(1))?;
            let r =
                self.ip_polygon_integrate(facet, hp_param, index, facets, vertices, &next, &d1)?;
            result = self.pv_add(&result, &r)?;
        }
        self.pv_div(&result, &self.pv_add(degree, &Pv::int(2))?)
    }
    fn ip_distance_to_side(&self, point: &Pv, line_seg: &Pv, a: &Pv) -> Result<Pv> {
        let xs = self.pv_unpack(line_seg, 2)?;
        let (x1, x2) = (&xs[0], &xs[1]);
        let mut rev_normal = vec![];
        for i in self.pv_items(a)? {
            let si = Pv::E(self.pv_sympify(&i)?);
            let t = self.pv_mul(&Pv::int(-1), &si)?;
            rev_normal.push(self.pv_div(&t, &self.ip_norm(a)?)?);
        }
        let mut vector = vec![];
        for i in 0..3 {
            vector.push(self.pv_sub(&self.pv_index(x2, i)?, &self.pv_index(x1, i)?)?);
        }
        let v = Pv::List(vector.clone());
        let mut unit = vec![];
        for c in &vector {
            unit.push(self.pv_div(c, &self.ip_norm(&v)?)?);
        }
        let origin = Pv::Tuple(vec![Pv::int(0), Pv::int(0), Pv::int(0)]);
        let n_side = self.ip_cross_product(&origin, &Pv::List(rev_normal), &Pv::List(unit))?;
        let start = self.pv_index(line_seg, 0)?;
        let mut vectorx0 = vec![];
        for i in 0..3 {
            vectorx0.push(self.pv_sub(&self.pv_index(&start, i)?, &self.pv_index(point, i)?)?);
        }
        let mut dot = Pv::int(0);
        for (i, v) in vectorx0.iter().enumerate() {
            dot = self.pv_add(&dot, &self.pv_mul(v, &self.pv_index(&n_side, i as i64)?)?)?;
        }
        Ok(dot)
    }
    fn ip_lineseg_integrate(
        &self,
        polygon: &Pv,
        index: &Pv,
        line_seg: &Pv,
        expr: &Pv,
        degree: &Pv,
    ) -> Result<Pv> {
        let e = self.pv_sympify(expr)?;
        let expr = Pv::E(e.clone());
        if self.pv_is_zero(&expr)? {
            return Ok(self.ip_zero());
        }
        let mut result = self.ip_zero();
        let x0 = self.pv_index(line_seg, 0)?;
        let x1 = self.pv_index(line_seg, 1)?;
        let mut diff = vec![];
        for i in 0..3 {
            diff.push(self.pv_sub(&self.pv_index(&x1, i)?, &self.pv_index(&x0, i)?)?);
        }
        let distance = self.ip_norm(&Pv::Tuple(diff))?;
        let term = if crate::build::logic::is_expr(&e) {
            Pv::E(self.ip_subs_point(&e, &self.ip_gens(3), &x1)?)
        } else {
            expr.clone()
        };
        result = self.pv_add(&result, &self.pv_mul(&distance, &term)?)?;
        let next = self.ip_gradient_dot(&e, &x0, 3)?;
        let d1 = self.pv_sub(degree, &Pv::int(1))?;
        let r = self.ip_lineseg_integrate(polygon, index, line_seg, &next, &d1)?;
        result = self.pv_add(&result, &r)?;
        self.pv_div(&result, &self.pv_add(degree, &Pv::int(1))?)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntpolyReductionContextInternal {
    fn ip_zero(&self) -> Pv;
    /// `diff(expr, x)*x0[0] + diff(expr, y)*x0[1] (+ diff(expr, z)*x0[2])`.
    fn ip_gradient_dot(&self, expr: &Expr, x0: &Pv, n: usize) -> Result<Pv>;
    /// `expr.subs({gens[0]: point[0], ...})`.
    fn ip_subs_point(&self, expr: &Expr, gens: &[Expr], point: &Pv) -> Result<Expr>;
    /// The sides `(vertices[f[i]], vertices[f[i + 1]])` of a face.
    fn ip_face_sides(&self, facet: &Pv, vertices: &Pv) -> Result<Vec<Pv>>;
}

impl IntpolyReductionContextInternal for crate::Context {
    fn ip_zero(&self) -> Pv {
        Pv::E(self.zero())
    }
    fn ip_gradient_dot(&self, expr: &Expr, x0: &Pv, n: usize) -> Result<Pv> {
        let gens = self.ip_gens(n);
        let mut acc: Option<Pv> = None;
        for (i, g) in gens.iter().enumerate() {
            let t = self.pv_mul(
                &Pv::E(crate::diff::diff(expr, g)?),
                &self.pv_index(x0, i as i64)?,
            )?;
            acc = Some(match acc {
                None => t,
                Some(a) => self.pv_add(&a, &t)?,
            });
        }
        Ok(acc.expect("gens"))
    }
    fn ip_subs_point(&self, expr: &Expr, gens: &[Expr], point: &Pv) -> Result<Expr> {
        let mut pairs = vec![];
        for (i, g) in gens.iter().enumerate() {
            pairs.push((
                g.clone(),
                self.pv_sympify(&self.pv_index(point, i as i64)?)?,
            ));
        }
        self.subs_dict(expr, &pairs)
    }
    fn ip_face_sides(&self, facet: &Pv, vertices: &Pv) -> Result<Vec<Pv>> {
        let idx = self.pv_items(facet)?;
        let n = idx.len();
        let mut out = vec![];
        for (i, fac) in idx.iter().enumerate() {
            let next = self.pv_index(facet, ((i + 1) % n) as i64)?;
            out.push(Pv::Tuple(vec![
                self.pv_get(vertices, fac)?,
                self.pv_get(vertices, &next)?,
            ]));
        }
        Ok(out)
    }
}
