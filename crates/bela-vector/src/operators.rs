//! The differential operators: gradient, divergence and curl (evaluated,
//! or with `doit=False` as unevaluated derivatives), the unevaluated
//! `Gradient`, `Divergence`, `Curl` and `Laplacian`, the Laplacian and the
//! directional derivative, in any orthogonal coordinate system. A field in
//! several systems is split by the product rules.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Family, class, is_coordsys, is_numeric_zero, is_vector, value_error};
use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use crate::order::sympy_args;

/// Whether `e` is one of the vectors a product splits off in the product
/// rules (`isinstance(i, (Vector, Cross, Gradient))`).
fn is_field_vector(e: &Expr) -> bool {
    is_vector(e) || class(e) == Some(Compound::Gradient)
}

fn is_product(e: &Expr) -> bool {
    matches!(e.node(), Node::Mul(_)) || class(e) == Some(Compound::VectorMul)
}

fn is_sum(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_)) || class(e) == Some(Compound::VectorAdd)
}

/// Two sets of systems are the same (`frozenset` equality).
fn same_systems(a: &[Expr], b: &[Expr]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OperatorsContext {
    /// `_get_coord_systems(expr)`: the systems an expression is defined
    /// in, in the order they are first met.
    fn coord_systems(&self, e: &Expr) -> Vec<Expr>;
    /// The unevaluated operator node `k(e)`.
    fn operator_node(&self, k: Compound, e: &Expr) -> Expr;
    /// `gradient(scalar_field, doit)`.
    fn gradient(&self, f: &Expr, doit: bool) -> Result<Expr>;
    /// `divergence(vect, doit)`.
    fn divergence(&self, v: &Expr, doit: bool) -> Result<Expr>;
    /// `curl(vect, doit)`.
    fn curl(&self, v: &Expr, doit: bool) -> Result<Expr>;
    /// `laplacian(expr)`.
    fn laplacian(&self, e: &Expr) -> Result<Expr>;
    /// `directional_derivative(field, direction_vector)`.
    fn directional_derivative(&self, field: &Expr, direction: &Expr) -> Result<Expr>;
}

impl OperatorsContext for crate::Context {
    fn coord_systems(&self, e: &Expr) -> Vec<Expr> {
        let mut found: Vec<Expr> = Vec::new();
        let mut stack = vec![e.clone()];
        while let Some(n) = stack.pop() {
            if is_coordsys(&n) {
                if !found.contains(&n) {
                    found.push(n);
                }
                continue;
            }
            stack.extend(sympy_args(&n).into_iter().rev());
        }
        found
    }
    fn operator_node(&self, k: Compound, e: &Expr) -> Expr {
        self.vnode(k, vec![e.clone()])
    }
    fn gradient(&self, f: &Expr, doit: bool) -> Result<Expr> {
        let systems = self.coord_systems(f);
        match systems.len() {
            0 => Ok(self.vector_zero()),
            1 => {
                let sys = &systems[0];
                let h = self.lame_coefficients(sys)?;
                let ijk = self.base_vectors(sys);
                let xyz = self.base_scalars(sys);
                let mut terms = Vec::with_capacity(3);
                for n in 0..3 {
                    let d = self.vec_py_div(&self.derivative_of(f, &xyz[n])?, &h[n])?;
                    terms.push(self.vec_py_mul(&d, &ijk[n])?);
                }
                let out = self.vec_py_fold(terms)?;
                if doit { self.doit(&out) } else { Ok(out) }
            }
            _ => {
                if is_sum(f) {
                    let terms = sympy_args(f)
                        .iter()
                        .map(|t| self.gradient(t, true))
                        .collect::<Result<Vec<_>>>()?;
                    return self.basis_add(Family::Vector, &terms);
                }
                if is_product(f) {
                    let mut groups: Vec<(Vec<Expr>, Expr)> = Vec::new();
                    for a in sympy_args(f) {
                        let key = self.coord_systems(&a);
                        match groups.iter_mut().find(|(k, _)| same_systems(k, &key)) {
                            Some(g) => g.1 = self.vec_py_mul(&g.1, &a)?,
                            None => groups.push((key, self.vec_py_mul(&self.one(), &a)?)),
                        }
                    }
                    let mut terms = Vec::with_capacity(groups.len());
                    for (_, g) in groups {
                        let rest = self.vec_py_div(f, &g)?;
                        terms.push(self.vec_py_mul(&rest, &self.gradient(&g, true)?)?);
                    }
                    return self.basis_add(Family::Vector, &terms);
                }
                Ok(self.operator_node(Compound::Gradient, f))
            }
        }
    }
    fn divergence(&self, v: &Expr, doit: bool) -> Result<Expr> {
        let systems = self.coord_systems(v);
        let unevaluated = matches!(
            class(v),
            Some(Compound::Cross | Compound::Curl | Compound::Gradient)
        );
        match systems.len() {
            0 => Ok(self.zero()),
            1 => {
                if unevaluated {
                    return Ok(self.operator_node(Compound::Divergence, v));
                }
                let sys = &systems[0];
                let h = self.lame_coefficients(sys)?;
                let ijk = self.base_vectors(sys);
                let xyz = self.base_scalars(sys);
                let hhh = self.mul_(h.clone());
                let mut terms = Vec::with_capacity(3);
                for (n, (a, b)) in [(1, 2), (2, 0), (0, 1)].into_iter().enumerate() {
                    let c = self.vec_dot(v, &ijk[n])?;
                    let d = self.diff_conditional(&c, &xyz[n], &h[a], &h[b])?;
                    terms.push(self.div_(&d, &hhh));
                }
                let res = self.add_(terms);
                if doit { self.doit(&res) } else { Ok(res) }
            }
            _ => {
                if is_sum(v) {
                    let terms = sympy_args(v)
                        .iter()
                        .map(|t| self.divergence(t, doit))
                        .collect::<Result<Vec<_>>>()?;
                    return Ok(self.add_(terms));
                }
                if is_product(v) {
                    let (vector, scalar) = self.split_product(v, "divergence")?;
                    let dot = self.dot_node(&vector, &self.gradient(&scalar, true)?);
                    let rest = self.vec_py_mul(&scalar, &self.divergence(&vector, doit)?)?;
                    let res = self.vec_py_add(&dot, &rest)?;
                    return if doit { self.doit(&res) } else { Ok(res) };
                }
                if unevaluated {
                    return Ok(self.operator_node(Compound::Divergence, v));
                }
                Err(value_error("Invalid argument for divergence"))
            }
        }
    }
    fn curl(&self, v: &Expr, doit: bool) -> Result<Expr> {
        let systems = self.coord_systems(v);
        match systems.len() {
            0 => Ok(self.vector_zero()),
            1 => {
                let sys = &systems[0];
                let ijk = self.base_vectors(sys);
                let xyz = self.base_scalars(sys);
                let h = self.lame_coefficients(sys)?;
                let c: Vec<Expr> = ijk
                    .iter()
                    .map(|u| self.vec_dot(v, u))
                    .collect::<Result<_>>()?;
                let mut out = self.vector_zero();
                // (a, b, p, q): d(c_a h_a)/dx_p - d(c_b h_b)/dx_q along n.
                for (n, (a, p, b, q)) in [(2, 1, 1, 2), (0, 2, 2, 0), (1, 0, 0, 1)]
                    .into_iter()
                    .enumerate()
                {
                    let d1 =
                        self.derivative_of(&self.mul_(vec![c[a].clone(), h[a].clone()]), &xyz[p])?;
                    let d2 =
                        self.derivative_of(&self.mul_(vec![c[b].clone(), h[b].clone()]), &xyz[q])?;
                    let num = self.vec_py_mul(&self.sub_(&d1, &d2), &ijk[n])?;
                    let den = self.mul_((0..3).filter(|m| *m != n).map(|m| h[m].clone()).collect());
                    out = self.vec_py_add(&out, &self.vec_py_div(&num, &den)?)?;
                }
                if doit { self.doit(&out) } else { Ok(out) }
            }
            _ => {
                if is_sum(v) {
                    let args = sympy_args(v);
                    let first = &systems[0];
                    let expressed = args
                        .iter()
                        .map(|t| self.express(t, first, None, true))
                        .collect::<Result<Vec<_>>>();
                    let args = match expressed {
                        Ok(a) => a,
                        Err(crate::Error::InvalidArgument(_)) => args,
                        Err(e) => return Err(e),
                    };
                    let terms = args
                        .iter()
                        .map(|t| self.curl(t, doit))
                        .collect::<Result<Vec<_>>>()?;
                    return self.basis_add(Family::Vector, &terms);
                }
                if is_product(v) {
                    let (vector, scalar) = self.split_product(v, "curl")?;
                    let cross = self.cross_node(&self.gradient(&scalar, true)?, &vector)?;
                    let cross = self.doit(&cross)?;
                    let rest = self.vec_py_mul(&scalar, &self.curl(&vector, doit)?)?;
                    let res = self.vec_py_add(&cross, &rest)?;
                    return if doit { self.doit(&res) } else { Ok(res) };
                }
                if matches!(
                    class(v),
                    Some(Compound::Cross | Compound::Curl | Compound::Gradient)
                ) {
                    return Ok(self.operator_node(Compound::Curl, v));
                }
                Err(value_error("Invalid argument for curl"))
            }
        }
    }
    fn laplacian(&self, e: &Expr) -> Result<Expr> {
        if is_vector(e) {
            let g = self.gradient(&self.divergence(e, true)?, true)?;
            let c = self.curl(&self.curl(e, true)?, true)?;
            return self.doit(&self.vec_py_sub(&g, &c)?);
        }
        let g = self.gradient(e, false)?;
        self.doit(&self.divergence(&g, false)?)
    }
    fn directional_derivative(&self, field: &Expr, direction: &Expr) -> Result<Expr> {
        let systems = self.coord_systems(field);
        let Some(sys) = systems.first() else {
            return Ok(if is_vector(field) {
                self.vector_zero()
            } else {
                self.zero()
            });
        };
        let field = self.express(field, sys, None, true)?;
        let ijk = self.base_vectors(sys);
        let xyz = self.base_scalars(sys);
        let mut terms = Vec::with_capacity(3);
        for n in 0..3 {
            let d = self.vec_dot(direction, &ijk[n])?;
            let df = if super::hooks::has_components(&field) {
                self.map_components(&field, |v| self.diff1(v, &xyz[n]))?
            } else {
                self.diff1(&field, &xyz[n])?
            };
            terms.push(self.vec_py_mul(&d, &df)?);
        }
        let mut out = self.vec_py_fold(terms)?;
        if out.is_zero() && is_vector(&field) {
            out = self.vector_zero();
        }
        Ok(out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait OperatorsContextInternal {
    /// `Derivative(e, x)`, unevaluated.
    fn derivative_of(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `_diff_conditional(expr, base_scalar, coeff_1, coeff_2)`.
    fn diff_conditional(&self, e: &Expr, x: &Expr, c1: &Expr, c2: &Expr) -> Result<Expr>;
    /// The vector and the scalar of a product (`_split` in the product
    /// rules of `curl` and `divergence`).
    fn split_product(&self, v: &Expr, what: &str) -> Result<(Expr, Expr)>;
}

impl OperatorsContextInternal for crate::Context {
    fn derivative_of(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        self.derivative_(e, vec![(x.clone(), self.one())], false)
    }
    fn diff_conditional(&self, e: &Expr, x: &Expr, c1: &Expr, c2: &Expr) -> Result<Expr> {
        let sys = self.system_of(x);
        let new = self.express(e, &sys, None, true)?;
        let arg = self.mul_(vec![c1.clone(), c2.clone(), new]);
        if is_numeric_zero(&arg) {
            return Ok(self.zero());
        }
        self.derivative_of(&arg, x)
    }
    fn split_product(&self, v: &Expr, what: &str) -> Result<(Expr, Expr)> {
        let args = sympy_args(v);
        let Some(vector) = args.iter().find(|a| is_field_vector(a)).cloned() else {
            return Err(value_error(format!("Invalid argument for {what}")));
        };
        let scalar = self.mul_(args.into_iter().filter(|a| !is_field_vector(a)).collect());
        Ok((vector, scalar))
    }
}
