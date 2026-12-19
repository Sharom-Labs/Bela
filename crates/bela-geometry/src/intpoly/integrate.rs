//! `polytope_integrate` and the reductions it uses: `main_integrate`
//! (2-polytopes), `main_integrate3d` (3-polytopes) and
//! `_polynomial_integrate`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::helpers::is_polygon;
use super::pyval::{Cmp, Pv};
use crate::error::{Error, Result};

fn type_error(msg: &str) -> Error {
    Error::Type(msg.into())
}

/// `v[p0][p1]... = value` in nested lists.
fn set_path(v: &mut Pv, path: &[usize], value: Pv) {
    let mut cur = v;
    for &k in &path[..path.len() - 1] {
        match cur {
            Pv::List(items) | Pv::Tuple(items) => cur = &mut items[k],
            _ => return,
        }
    }
    if let Pv::List(items) | Pv::Tuple(items) = cur {
        items[path[path.len() - 1]] = value;
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntpolyIntegrateContext {
    /// `polytope_integrate(poly, expr, clockwise=, max_degree=)`: the
    /// integral of a polynomial (or of each of a list, or of every monomial
    /// up to `max_degree`) over a 2- or 3-polytope.
    fn ip_polytope_integrate(
        &self,
        poly: &Pv,
        expr: &Pv,
        clockwise: &Pv,
        max_degree: &Pv,
    ) -> Result<Pv>;
    /// `main_integrate(expr, facets, hp_params, max_degree)`: the integral
    /// over a polygon, by Stokes's and Euler's theorems.
    fn ip_main_integrate(
        &self,
        expr: &Pv,
        facets: &Pv,
        hp_params: &Pv,
        max_degree: &Pv,
    ) -> Result<Pv>;
    /// `main_integrate3d(expr, facets, vertices, hp_params, max_degree)`:
    /// the integral over a 3-polytope, by Stokes's and Euler's theorems.
    fn ip_main_integrate3d(
        &self,
        expr: &Pv,
        facets: &Pv,
        vertices: &Pv,
        hp_params: &Pv,
        max_degree: &Pv,
    ) -> Result<Pv>;
}

impl IntpolyIntegrateContext for crate::Context {
    fn ip_polytope_integrate(
        &self,
        poly: &Pv,
        expr: &Pv,
        clockwise: &Pv,
        max_degree: &Pv,
    ) -> Result<Pv> {
        let mut poly = poly.clone();
        if self.pv_truthy(clockwise)? {
            if is_polygon(&poly) {
                let pts = self.ip_point_sort(&poly, &Pv::None, &Pv::Bool(true))?;
                let args: Vec<_> = self
                    .pv_items(&pts)?
                    .iter()
                    .map(|p| self.pv_garg(p))
                    .collect();
                let kw = [("evaluate".to_string(), crate::GArg::Bool(false))];
                poly = Pv::E(self.geom_new("Polygon", &args, &kw)?);
            } else {
                return Err(type_error(
                    "clockwise=True works for only 2-PolytopeV-representation input",
                ));
            }
        }
        let hp_params;
        let facets;
        let mut vertices = None;
        if is_polygon(&poly) {
            hp_params = self.ip_hyperplane_parameters(&poly, &Pv::None)?;
            let p = poly.expr().expect("polygon");
            facets = Pv::List(self.polygon_sides(p)?.into_iter().map(Pv::E).collect());
        } else if self.pv_len(&self.pv_index(&poly, 0)?)? == 2 {
            let plen = self.pv_len(&poly)? as i64;
            if self.pv_len(&self.pv_index(&self.pv_index(&poly, 0)?, 0)?)? == 2 {
                let plane = Pv::Str("plane2D".into());
                let mut intersections = vec![];
                for i in 0..plen {
                    intersections.push(self.ip_intersection(
                        &self.pv_index(&poly, (i - 1).rem_euclid(plen))?,
                        &self.pv_index(&poly, i)?,
                        &plane,
                    )?);
                }
                hp_params = poly.clone();
                let n = intersections.len();
                let mut segs = vec![];
                for i in 0..n {
                    let args = [
                        self.pv_garg(&intersections[i]),
                        self.pv_garg(&intersections[(i + 1) % n]),
                    ];
                    segs.push(Pv::E(self.geom_new("Segment2D", &args, &[])?));
                }
                facets = Pv::List(segs);
            } else {
                return Err(Error::NotImplemented(
                    "Integration for H-representation 3Dcase not implemented yet.".into(),
                ));
            }
        } else {
            let v = self.pv_index(&poly, 0)?;
            facets = Pv::List(self.pv_items(&poly)?.into_iter().skip(1).collect());
            hp_params = self.ip_hyperplane_parameters(&facets, &v)?;
            if max_degree.is_none() {
                if expr.is_none() {
                    return Err(type_error(
                        "Input expression must be a valid SymPy expression",
                    ));
                }
                return self.ip_main_integrate3d(expr, &facets, &v, &hp_params, &Pv::None);
            }
            vertices = Some(v);
        }
        if !max_degree.is_none() {
            let mut result = Pv::Dict(vec![]);
            let mut expr = expr.clone();
            if !expr.is_none() {
                let mut f_expr = vec![];
                for e in self.pv_items(&expr)? {
                    let d = self.ip_decompose(&e, false)?;
                    let Pv::Dict(items) = &d else { unreachable!() };
                    if items.len() == 1 && !self.pv_truthy(&items[0].0)? {
                        f_expr.push(e);
                    } else {
                        let se = self.pv_sympify(&e)?;
                        let td = self.ip_poly_total_degree(&se)?;
                        if self.pv_cmp(Cmp::Le, &td, max_degree)? {
                            f_expr.push(e);
                        }
                    }
                }
                expr = Pv::List(f_expr);
            }
            let first = self.pv_index(&hp_params, 0)?;
            let result_dict = if self.pv_len(&self.pv_index(&first, 0)?)? == 3 {
                let v = vertices.ok_or_else(|| {
                    Error::UnboundLocal(
                        "cannot access local variable 'vertices' where it is not associated with a value"
                            .into(),
                    )
                })?;
                self.ip_main_integrate3d(&Pv::int(0), &facets, &v, &hp_params, max_degree)?
            } else {
                self.ip_main_integrate(&Pv::int(0), &facets, &hp_params, max_degree)?
            };
            if expr.is_none() {
                return Ok(result_dict);
            }
            for p in self.pv_items(&expr)? {
                let p = Pv::E(self.pv_sympify(&p)?);
                if result.dict_find(self, &p)?.is_some() {
                    continue;
                }
                if self.pv_is_zero(&p)? {
                    result.dict_set(self, Pv::E(self.zero()), Pv::E(self.zero()))?;
                    continue;
                }
                let mut integral_value = Pv::E(self.zero());
                for monom in self.pv_items(&self.ip_decompose(&p, true)?)? {
                    let monom = self.pv_sympify(&monom)?;
                    let monom = self.nsimplify(&monom, &Default::default())?;
                    let (coeff, m) = self.ip_strip(&monom)?;
                    let v = self.pv_get(&result_dict, &Pv::E(m))?;
                    integral_value =
                        self.pv_add(&integral_value, &self.pv_mul(&v, &Pv::E(coeff))?)?;
                }
                result.dict_set(self, p, integral_value)?;
            }
            return Ok(result);
        }
        if expr.is_none() {
            return Err(type_error(
                "Input expression must be a valid SymPy expression",
            ));
        }
        self.ip_main_integrate(expr, &facets, &hp_params, &Pv::None)
    }
    fn ip_main_integrate(
        &self,
        expr: &Pv,
        facets: &Pv,
        hp_params: &Pv,
        max_degree: &Pv,
    ) -> Result<Pv> {
        let dims = self.ip_dims(2);
        let dim_length = Pv::int(2);
        if self.pv_truthy(max_degree)? {
            let mut result = Pv::Dict(vec![]);
            let mut grad_terms = vec![Pv::List(vec![Pv::int(0); 4])];
            grad_terms.extend(self.pv_items(&self.ip_gradient_terms(max_degree, &Pv::int(2))?)?);
            let mut grad = Pv::List(grad_terms);
            for (facet_count, hp) in self.pv_items(hp_params)?.iter().enumerate() {
                let a = self.pv_index(hp, 0)?;
                let b = self.pv_index(hp, 1)?;
                let fc = Pv::int(facet_count as i64);
                let x0 = self
                    .ip_points(&self.pv_index(facets, facet_count as i64)?)?
                    .remove(0);
                let n = self.pv_len(&grad)?;
                for i in 0..n {
                    let monom = self.pv_index(&grad, i as i64)?;
                    let parts = self.pv_unpack(&monom, 4)?;
                    let (m, x_d, y_d) = (&parts[0], &parts[1], &parts[2]);
                    let value = result.dict_get(self, m)?;
                    let mut degree = Pv::E(self.zero());
                    let vob = if self.pv_is_zero(&b)? {
                        Pv::E(self.zero())
                    } else {
                        degree = self.pv_add(x_d, y_d)?;
                        self.ip_integration_reduction_dynamic(
                            facets,
                            &fc,
                            &a,
                            &b,
                            m,
                            &degree,
                            &dims,
                            x_d,
                            y_d,
                            max_degree,
                            &x0,
                            &grad,
                            &Pv::int(i as i64),
                            &Pv::None,
                            &Pv::None,
                        )?
                    };
                    set_path(&mut grad, &[i, 3], vob.clone());
                    let scale = self.pv_div(&b, &self.ip_norm(&a)?)?;
                    let term = self.pv_div(
                        &self.pv_mul(&vob, &scale)?,
                        &self.pv_add(&dim_length, &degree)?,
                    )?;
                    match value {
                        Some(_) => {
                            let old = self.pv_get(&result, m)?;
                            result.dict_set(self, m.clone(), self.pv_add(&old, &term)?)?;
                        }
                        None => result.dict_set(self, m.clone(), term)?,
                    }
                }
            }
            return Ok(result);
        }
        if let Pv::List(items) = expr {
            let mut out = Pv::Dict(vec![]);
            for e in items {
                let v =
                    self.ip_polynomial_integrate(&self.ip_decompose(e, false)?, facets, hp_params)?;
                out.dict_set(self, e.clone(), v)?;
            }
            return Ok(out);
        }
        let polynomials = self.ip_decompose(expr, false)?;
        self.ip_polynomial_integrate(&polynomials, facets, hp_params)
    }
    fn ip_main_integrate3d(
        &self,
        expr: &Pv,
        facets: &Pv,
        vertices: &Pv,
        hp_params: &Pv,
        max_degree: &Pv,
    ) -> Result<Pv> {
        let dims = self.ip_dims(3);
        let dim_length = Pv::int(3);
        if self.pv_truthy(max_degree)? {
            let mut grad = self.ip_gradient_terms(max_degree, &Pv::int(3))?;
            // `flat_list`: the paths of the terms in `grad_terms`.
            let mut flat = vec![];
            for (z, zt) in self.pv_items(&grad)?.iter().enumerate() {
                for (x, xt) in self.pv_items(zt)?.iter().enumerate() {
                    for y in 0..self.pv_len(xt)? {
                        flat.push([z, x, y]);
                    }
                }
            }
            let term_at = |g: &Pv, p: &[usize; 3]| -> Result<Pv> {
                let mut t = g.clone();
                for &k in p {
                    t = self.pv_index(&t, k as i64)?;
                }
                Ok(t)
            };
            let mut result = Pv::Dict(vec![]);
            for p in &flat {
                let t = term_at(&grad, p)?;
                result.dict_set(self, self.pv_index(&t, 0)?, Pv::int(0))?;
            }
            for (facet_count, hp) in self.pv_items(hp_params)?.iter().enumerate() {
                let a = self.pv_index(hp, 0)?;
                let b = self.pv_index(hp, 1)?;
                let fc = Pv::int(facet_count as i64);
                let face = self.pv_index(facets, facet_count as i64)?;
                let x0 = self.pv_get(vertices, &self.pv_index(&face, 0)?)?;
                for (i, p) in flat.iter().enumerate() {
                    let monom = term_at(&grad, p)?;
                    let parts = self.pv_unpack(&monom, 8)?;
                    let (e, x_d, y_d, z_d) = (&parts[0], &parts[1], &parts[2], &parts[3]);
                    let (z_index, y_index, x_index) = (&parts[4], &parts[5], &parts[6]);
                    let degree = self.pv_add(&self.pv_add(x_d, y_d)?, z_d)?;
                    let vof = if self.pv_is_zero(&b)? {
                        Pv::E(self.zero())
                    } else {
                        self.ip_integration_reduction_dynamic(
                            facets,
                            &fc,
                            &a,
                            &b,
                            e,
                            &degree,
                            &dims,
                            x_index,
                            y_index,
                            z_index,
                            &x0,
                            &grad,
                            &Pv::int(i as i64),
                            vertices,
                            hp,
                        )?
                    };
                    set_path(&mut grad, &[p[0], p[1], p[2], 7], vof.clone());
                    let scale = self.pv_div(&b, &self.ip_norm(&a)?)?;
                    let den =
                        self.pv_add(&self.pv_add(&self.pv_add(&dim_length, x_d)?, y_d)?, z_d)?;
                    let term = self.pv_div(&self.pv_mul(&vof, &scale)?, &den)?;
                    let old = self.pv_get(&result, e)?;
                    result.dict_set(self, e.clone(), self.pv_add(&old, &term)?)?;
                }
            }
            return Ok(result);
        }
        let mut integral_value = Pv::E(self.zero());
        let polynomials = self.ip_decompose(expr, false)?;
        let Pv::Dict(parts) = &polynomials else {
            unreachable!()
        };
        for (deg, _) in parts {
            let mut poly_contribute = Pv::E(self.zero());
            for (i, facet) in self.pv_items(facets)?.iter().enumerate() {
                let hp = self.pv_index(hp_params, i as i64)?;
                let b = self.pv_index(&hp, 1)?;
                if self.pv_is_zero(&b)? {
                    continue;
                }
                let pi = self.ip_polygon_integrate(
                    facet,
                    &hp,
                    &Pv::int(i as i64),
                    facets,
                    vertices,
                    expr,
                    deg,
                )?;
                let normal = Pv::Tuple(self.pv_items(&self.pv_index(&hp, 0)?)?);
                let scale = self.pv_div(&b, &self.ip_norm(&normal)?)?;
                poly_contribute = self.pv_add(&poly_contribute, &self.pv_mul(&pi, &scale)?)?;
            }
            poly_contribute = self.pv_div(&poly_contribute, &self.pv_add(&dim_length, deg)?)?;
            integral_value = self.pv_add(&integral_value, &poly_contribute)?;
        }
        Ok(integral_value)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntpolyIntegrateContextInternal {
    /// `(x, y)` or `(x, y, z)` as a tuple.
    fn ip_dims(&self, n: usize) -> Pv;
    /// `_polynomial_integrate(polynomials, facets, hp_params)`: the
    /// integral over a polygon of a polynomial given by its homogeneous
    /// parts.
    fn ip_polynomial_integrate(&self, polynomials: &Pv, facets: &Pv, hp_params: &Pv) -> Result<Pv>;
}

impl IntpolyIntegrateContextInternal for crate::Context {
    fn ip_dims(&self, n: usize) -> Pv {
        Pv::Tuple(self.ip_gens(n).into_iter().map(Pv::E).collect())
    }
    fn ip_polynomial_integrate(&self, polynomials: &Pv, facets: &Pv, hp_params: &Pv) -> Result<Pv> {
        let dims = self.ip_dims(2);
        let dim_length = Pv::int(2);
        let mut integral_value = Pv::E(self.zero());
        let Pv::Dict(parts) = polynomials else {
            unreachable!()
        };
        for (deg, p) in parts {
            let mut poly_contribute = Pv::E(self.zero());
            for (facet_count, hp) in self.pv_items(hp_params)?.iter().enumerate() {
                let a = self.pv_index(hp, 0)?;
                let b = self.pv_index(hp, 1)?;
                let fc = Pv::int(facet_count as i64);
                let vob = self.ip_integration_reduction(facets, &fc, &a, &b, p, &dims, deg)?;
                let scale = self.pv_div(&b, &self.ip_norm(&a)?)?;
                poly_contribute = self.pv_add(&poly_contribute, &self.pv_mul(&vob, &scale)?)?;
            }
            poly_contribute = self.pv_div(&poly_contribute, &self.pv_add(&dim_length, deg)?)?;
            integral_value = self.pv_add(&integral_value, &poly_contribute)?;
        }
        Ok(integral_value)
    }
}
