//! `ParametricRegion(Tuple(definition), *bounds)`, a region given by a
//! parametrization (each bound a parameter or `Tuple(parameter, lower,
//! upper)`), and `ImplicitRegion(Tuple(variables), equation)`, the points
//! satisfying `equation = 0` (its methods are in
//! [`super::implicit_region`]), and the integrals over regions.
use crate::prelude::RootContext;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::value_error;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RegionsContext {
    /// `ParametricRegion(definition, *bounds)`, with a tuple definition and
    /// the bounds sympified (tuples as `Tuple`s).
    fn parametric_region(&self, definition: Vec<Expr>, bounds: &[Expr]) -> Result<Expr>;
    /// The parameters of a `ParametricRegion`.
    fn region_parameters(&self, r: &Expr) -> Vec<Expr>;
    /// The limits of a `ParametricRegion`: `(parameter, lower, upper)`.
    fn region_limits(&self, r: &Expr) -> Vec<[Expr; 3]>;
    /// `ImplicitRegion(variables, equation)` (an `Eq` becomes `lhs - rhs`).
    fn implicit_region(&self, variables: Vec<Expr>, equation: &Expr) -> Expr;
    /// `ParametricIntegral(field, region)`: the line, surface or volume
    /// integral of a field over a parametric region, by its dimensions.
    fn parametric_integral(&self, field: &Expr, region: &Expr) -> Result<Expr>;
}

impl RegionsContext for crate::Context {
    fn parametric_region(&self, definition: Vec<Expr>, bounds: &[Expr]) -> Result<Expr> {
        for b in bounds.iter().filter(|b| is_tuple(b)) {
            if b.args().len() != 3 {
                return Err(value_error(
                    "Tuple should be in the form (parameter, lowerbound, upperbound)",
                ));
            }
        }
        let mut args = vec![self.tuple_(definition)];
        args.extend(bounds.iter().cloned());
        Ok(self.vnode(Compound::ParametricRegion, args))
    }
    fn region_parameters(&self, r: &Expr) -> Vec<Expr> {
        r.args()[1..]
            .iter()
            .map(|b| {
                if is_tuple(b) {
                    b.args()[0].clone()
                } else {
                    b.clone()
                }
            })
            .collect()
    }
    fn region_limits(&self, r: &Expr) -> Vec<[Expr; 3]> {
        r.args()[1..]
            .iter()
            .filter(|b| is_tuple(b))
            .map(|b| {
                let a = b.args();
                [a[0].clone(), a[1].clone(), a[2].clone()]
            })
            .collect()
    }
    fn implicit_region(&self, variables: Vec<Expr>, equation: &Expr) -> Expr {
        let equation = match equation.node() {
            Node::Compound(Compound::Equality, a) => self.sub_(&a[0], &a[1]),
            _ => equation.clone(),
        };
        self.vnode(
            Compound::ImplicitRegion,
            vec![self.tuple_(variables), equation],
        )
    }
    fn parametric_integral(&self, field: &Expr, region: &Expr) -> Result<Expr> {
        let systems = self.coord_systems(field);
        if systems.len() > 1 {
            return Err(value_error(""));
        }
        let sys = match systems.first() {
            Some(s) => s.clone(),
            None => self.coordsys_new(super::coordsys::CoordSysSpec {
                name: "C".into(),
                ..Default::default()
            })?,
        };
        let limits = self.region_limits(region);
        if limits.is_empty() {
            return Ok(self.zero());
        }
        let def = region.args()[0].args().to_vec();
        let (ijk, xyz) = (self.base_vectors(&sys), self.base_scalars(&sys));
        let mut r = self.vector_zero();
        let mut f = field.clone();
        for (n, d) in def.iter().enumerate() {
            r = self.vec_py_add(&r, &self.vec_py_mul(&ijk[n], d)?)?;
            if !systems.is_empty() {
                f = self.subs_(&f, &xyz[n], d)?;
            }
        }
        let lim = |p: &Expr| {
            limits
                .iter()
                .find(|l| l[0] == *p)
                .cloned()
                .expect("a limit")
        };
        let diff = |p: &Expr| -> Result<Expr> {
            if super::hooks::has_components(&r) {
                self.map_components(&r, |v| self.diff1(v, p))
            } else {
                self.diff1(&r, p)
            }
        };
        let opts = crate::build_simplify::SimplifyOpts::default();
        let params = self.region_parameters(region);
        let vector = super::is_vector(&f);
        match limits.len() {
            1 => {
                let p = &params[0];
                let rd = diff(p)?;
                let integrand = if vector {
                    self.vec_dot(&rd, &f)?
                } else {
                    self.vec_py_mul(&self.vec_magnitude(&rd)?, &f)?
                };
                self.vector_integrate_over(&self.simplify(&integrand, opts)?, &[lim(p)])
            }
            2 => {
                let uv = self.bounds_case(params, &limits);
                let normal = self.vec_cross(&diff(&uv[0])?, &diff(&uv[1])?)?;
                let normal = self.simplify(&normal, opts)?;
                let integrand = if vector {
                    self.vec_dot(&f, &normal)?
                } else {
                    self.vec_py_mul(&f, &self.vec_magnitude(&normal)?)?
                };
                let integrand = self.simplify(&integrand, opts)?;
                self.vector_integrate_over(&integrand, &[lim(&uv[0]), lim(&uv[1])])
            }
            _ => {
                let vars = self.bounds_case(params, &limits);
                let mut rows = Vec::new();
                for d in &def {
                    for v in &vars {
                        rows.push(self.diff1(d, v)?);
                    }
                }
                let m = crate::matrix_data::Matrix::new(def.len(), vars.len(), rows);
                let det = self
                    .matrix_det(&m, crate::matrix_data::DetMethod::Bareiss)
                    .map_err(|e| Error::InvalidArgument(e.to_string()))?;
                let integrand = self.simplify(&self.vec_py_mul(&f, &det)?, opts)?;
                let ls: Vec<[Expr; 3]> = vars.iter().map(lim).collect();
                self.vector_integrate_over(&integrand, &ls)
            }
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RegionsContextInternal {
    /// `integrate(f, *limits)`, with each limit `(x, a, b)` (each component
    /// of a vector or dyadic on its own).
    fn vector_integrate_over(&self, f: &Expr, limits: &[[Expr; 3]]) -> Result<Expr>;
    /// `ParametricIntegral._bounds_case`: the parameters in the order the
    /// bounds that depend on others need.
    fn bounds_case(&self, params: Vec<Expr>, limits: &[[Expr; 3]]) -> Vec<Expr>;
}

impl RegionsContextInternal for crate::Context {
    fn vector_integrate_over(&self, f: &Expr, limits: &[[Expr; 3]]) -> Result<Expr> {
        if super::hooks::has_components(f) {
            return self.map_components(f, |v| self.vector_integrate_over(v, limits));
        }
        let limits = limits.iter().map(|l| self.tuple_(l.to_vec())).collect();
        let i = self.limits_new_(Compound::Integral, f, limits, 1)?;
        if !crate::integration::is_integral(&i) {
            return Ok(i);
        }
        let hints = crate::integration::IntegralHints {
            deep: false,
            ..Default::default()
        };
        crate::integration::doit(self, &i, &hints)
    }
    fn bounds_case(&self, params: Vec<Expr>, limits: &[[Expr; 3]]) -> Vec<Expr> {
        let vars: Vec<Expr> = limits.iter().map(|l| l[0].clone()).collect();
        let mut edges: Vec<(Expr, Expr)> = Vec::new();
        for l in limits {
            for q in &vars {
                if *q != l[0] && (super::contains(&l[1], q) || super::contains(&l[2], q)) {
                    edges.push((l[0].clone(), q.clone()));
                }
            }
        }
        if edges.is_empty() {
            return params;
        }
        // topological_sort with default_sort_key: the smallest free node
        // first.
        let mut out = Vec::new();
        let mut left = vars;
        while !left.is_empty() {
            let mut free: Vec<&Expr> = left
                .iter()
                .filter(|n| !edges.iter().any(|(a, b)| b == *n && left.contains(a)))
                .collect();
            free.sort_by_cached_key(|n| crate::order::sort_key(n));
            let Some(n) = free.first().map(|n| (*n).clone()) else {
                break;
            };
            left.retain(|m| *m != n);
            out.push(n);
        }
        out
    }
}
