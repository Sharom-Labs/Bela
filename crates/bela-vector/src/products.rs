//! Products of vectors and dyadics: `dot` and `cross` (evaluated across
//! related systems, else the unevaluated `Dot` and `Cross`), the methods
//! `dot`, `cross` and `outer` of vectors and dyadics, and the methods
//! built on them (`magnitude`, `normalize`, `equals`, `projection`,
//! `to_matrix`, `separate`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Family, class, family, is_base_vector, is_dyadic, is_vector, is_zero_of, type_error};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::matrix_data::Matrix;
use crate::order::{sort_key, sympy_args};

/// Whether `e` is a sum: an `Add` or a `VectorAdd`.
fn is_sum(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_)) || class(e) == Some(Compound::VectorAdd)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ProductsContext {
    /// `Cross(expr1, expr2)`: with the arguments in canonical order, the
    /// sign outside (`Cross(v2, v1)` is `-Cross(v1, v2)`).
    fn cross_node(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Dot(expr1, expr2)`, with the arguments in canonical order.
    fn dot_node(&self, a: &Expr, b: &Expr) -> Expr;
    /// `cross(vect1, vect2)`.
    fn cross(&self, v1: &Expr, v2: &Expr) -> Result<Expr>;
    /// `dot(vect1, vect2)`.
    fn dot(&self, v1: &Expr, v2: &Expr) -> Result<Expr>;
    /// `a.dot(b)` for a vector or dyadic `a` and a vector or dyadic `b`
    /// (the boundary handles `Del` and checks the types).
    fn vec_dot(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a.cross(b)` for a vector or dyadic `a`.
    fn vec_cross(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a.outer(b)` (`a | b`): the dyadic of two vectors.
    fn outer(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `v.magnitude()`.
    fn vec_magnitude(&self, v: &Expr) -> Result<Expr>;
    /// `v.normalize()`.
    fn vec_normalize(&self, v: &Expr) -> Result<Expr>;
    /// `v.equals(other)`: whether two vectors are equal for all values of
    /// their symbols, across systems too.
    fn vec_equals(&self, v: &Expr, other: &Expr) -> Result<Option<bool>>;
    /// `v.projection(other, scalar)`.
    fn vec_projection(&self, v: &Expr, other: &Expr, scalar: bool) -> Result<Expr>;
    /// `v.to_matrix(system)`: the column of the components of a vector,
    /// or for a dyadic `to_matrix(system, second_system)` the 3x3 matrix.
    fn to_matrix(&self, v: &Expr, system: &Expr) -> Result<Matrix>;
    /// `d.to_matrix(system, second_system)` for a dyadic.
    fn dyadic_to_matrix(&self, d: &Expr, s1: &Expr, s2: &Expr) -> Result<Matrix>;
    /// `v.separate()`: the parts of a vector in each system it is defined
    /// in, in the order of its components.
    fn separate(&self, v: &Expr) -> Result<Vec<(Expr, Expr)>>;
}

impl ProductsContext for crate::Context {
    fn cross_node(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if sort_key(a) > sort_key(b) {
            let c = self.vnode(Compound::Cross, vec![b.clone(), a.clone()]);
            return self.vec_py_neg(&c);
        }
        Ok(self.vnode(Compound::Cross, vec![a.clone(), b.clone()]))
    }
    fn dot_node(&self, a: &Expr, b: &Expr) -> Expr {
        let mut v = vec![a.clone(), b.clone()];
        v.sort_by_cached_key(sort_key);
        self.vnode(Compound::Dot, v)
    }
    fn cross(&self, v1: &Expr, v2: &Expr) -> Result<Expr> {
        if is_sum(v1) {
            let terms = sympy_args(v1)
                .iter()
                .map(|t| self.cross(t, v2))
                .collect::<Result<Vec<_>>>()?;
            return self.basis_add(Family::Vector, &terms);
        }
        if is_sum(v2) {
            let terms = sympy_args(v2)
                .iter()
                .map(|t| self.cross(v1, t))
                .collect::<Result<Vec<_>>>()?;
            return self.basis_add(Family::Vector, &terms);
        }
        if is_base_vector(v1) && is_base_vector(v2) {
            let (s1, s2) = (self.system_of(v1), self.system_of(v2));
            if s1 == s2 {
                let (n1, n2) = (super::index_of(v1), super::index_of(v2));
                if n1 == n2 {
                    return Ok(self.vector_zero());
                }
                let n3 = 3 - n1 - n2;
                let sign = if (n1 + 1) % 3 == n2 { 1 } else { -1 };
                let b = self.base_vectors(&s1)[n3].clone();
                return self.vec_py_mul(&self.int(sign), &b);
            }
            return match self.express(v1, &s2, None, false) {
                Ok(v) => self.cross(&v, v2),
                Err(Error::InvalidArgument(_)) => self.cross_node(v1, v2),
                Err(e) => Err(e),
            };
        }
        if is_zero_of(v1) || is_zero_of(v2) {
            return Ok(self.vector_zero());
        }
        if class(v1) == Some(Compound::VectorMul) {
            let (b, m) = self.base_and_measure(v1).expect("a product");
            return self.vec_py_mul(&m, &self.cross(&b, v2)?);
        }
        if class(v2) == Some(Compound::VectorMul) {
            let (b, m) = self.base_and_measure(v2).expect("a product");
            return self.vec_py_mul(&m, &self.cross(v1, &b)?);
        }
        self.cross_node(v1, v2)
    }
    fn dot(&self, v1: &Expr, v2: &Expr) -> Result<Expr> {
        if is_sum(v1) {
            let terms = sympy_args(v1)
                .iter()
                .map(|t| self.dot(t, v2))
                .collect::<Result<Vec<_>>>()?;
            return Ok(self.add_(terms));
        }
        if is_sum(v2) {
            let terms = sympy_args(v2)
                .iter()
                .map(|t| self.dot(v1, t))
                .collect::<Result<Vec<_>>>()?;
            return Ok(self.add_(terms));
        }
        if is_base_vector(v1) && is_base_vector(v2) {
            let (s1, s2) = (self.system_of(v1), self.system_of(v2));
            if s1 == s2 {
                return Ok(if v1 == v2 { self.one() } else { self.zero() });
            }
            return match self.express(v2, &s1, None, false) {
                Ok(v) => self.dot(v1, &v),
                Err(Error::InvalidArgument(_)) => Ok(self.dot_node(v1, v2)),
                Err(e) => Err(e),
            };
        }
        if is_zero_of(v1) || is_zero_of(v2) {
            return Ok(self.zero());
        }
        if class(v1) == Some(Compound::VectorMul) {
            let (b, m) = self.base_and_measure(v1).expect("a product");
            return self.vec_py_mul(&m, &self.dot(&b, v2)?);
        }
        if class(v2) == Some(Compound::VectorMul) {
            let (b, m) = self.base_and_measure(v2).expect("a product");
            return self.vec_py_mul(&m, &self.dot(v1, &b)?);
        }
        Ok(self.dot_node(v1, v2))
    }
    fn vec_dot(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let zero = self.vector_zero();
        let mut out = zero.clone();
        match (family(a), family(b)) {
            (Some(Family::Vector), Some(Family::Dyadic)) => {
                if is_zero_of(a) {
                    return Ok(zero);
                }
                for (k, v) in self.components(b)? {
                    let d = self.vec_dot(&k.args()[0], a)?;
                    let t = self.vec_py_mul(&self.vec_py_mul(&d, &v)?, &k.args()[1])?;
                    out = self.vec_py_add(&out, &t)?;
                }
                Ok(out)
            }
            (Some(Family::Vector), Some(Family::Vector)) => self.dot(a, b),
            (Some(Family::Dyadic), _) if is_zero_of(b) => Ok(zero),
            (Some(Family::Dyadic), Some(Family::Vector)) => {
                for (k, v) in self.components(a)? {
                    let d = self.vec_dot(&k.args()[1], b)?;
                    let t = self.vec_py_mul(&self.vec_py_mul(&d, &v)?, &k.args()[0])?;
                    out = self.vec_py_add(&out, &t)?;
                }
                Ok(out)
            }
            (Some(Family::Dyadic), Some(Family::Dyadic)) => {
                let mut out = self.basis_zero(Family::Dyadic);
                for (k1, v1) in self.components(a)? {
                    for (k2, v2) in self.components(b)? {
                        let d = self.vec_dot(&k1.args()[1], &k2.args()[0])?;
                        let outer = self.outer(&k1.args()[0], &k2.args()[1])?;
                        let c = self.vec_py_mul(&self.vec_py_mul(&d, &v1)?, &v2)?;
                        out = self.vec_py_add(&out, &self.vec_py_mul(&c, &outer)?)?;
                    }
                }
                Ok(out)
            }
            (Some(Family::Vector), None) => Err(type_error(format!(
                "{b} is not a vector, dyadic or del operator"
            ))),
            _ => Err(type_error(format!(
                "Inner product is not defined for {} and Dyadics.",
                crate::order::class_name(b)
            ))),
        }
    }
    fn vec_cross(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let dzero = self.basis_zero(Family::Dyadic);
        if is_vector(a) {
            if !is_dyadic(b) {
                return self.cross(a, b);
            }
            if is_zero_of(a) {
                return Ok(dzero);
            }
            let mut out = dzero;
            for (k, v) in self.components(b)? {
                let c = self.vec_cross(a, &k.args()[0])?;
                let outer = self.outer(&c, &k.args()[1])?;
                out = self.vec_py_add(&out, &self.vec_py_mul(&v, &outer)?)?;
            }
            return Ok(out);
        }
        if *b == self.vector_zero() {
            return Ok(dzero);
        }
        if !is_vector(b) {
            return Err(type_error(format!(
                "{} not supported for cross with dyadics",
                crate::order::class_name(b)
            )));
        }
        let mut out = dzero;
        for (k, v) in self.components(a)? {
            let c = self.vec_cross(&k.args()[1], b)?;
            let outer = self.outer(&k.args()[0], &c)?;
            out = self.vec_py_add(&out, &self.vec_py_mul(&v, &outer)?)?;
        }
        Ok(out)
    }
    fn outer(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if !is_vector(b) {
            return Err(type_error("Invalid operand for outer product"));
        }
        if is_zero_of(a) || is_zero_of(b) {
            return Ok(self.basis_zero(Family::Dyadic));
        }
        let mut terms = Vec::new();
        for (k1, v1) in self.components(a)? {
            for (k2, v2) in self.components(b)? {
                let m = self.vec_py_mul(&v1, &v2)?;
                terms.push(self.vec_py_mul(&m, &self.base_dyadic(&k1, &k2)?)?);
            }
        }
        self.basis_add(Family::Dyadic, &terms)
    }
    fn vec_magnitude(&self, v: &Expr) -> Result<Expr> {
        Ok(self.sqrt_of(&self.vec_dot(v, v)?))
    }
    fn vec_normalize(&self, v: &Expr) -> Result<Expr> {
        if is_zero_of(v) {
            return Ok(v.clone());
        }
        self.vec_py_div(v, &self.vec_magnitude(v)?)
    }
    fn vec_equals(&self, v: &Expr, other: &Expr) -> Result<Option<bool>> {
        let d = self.vec_py_sub(v, other)?;
        let m2 = self.vec_dot(&d, &d)?;
        match self.equals(&m2, &self.zero()) {
            // Expr.equals's last resort: whether the expanded difference
            // is known to be zero.
            Err(Error::Unsupported(_) | Error::NotImplemented(_)) => {
                let e = self.expand(&m2)?;
                Ok(crate::assume::ask(&e, crate::assume::Fact::Zero))
            }
            r => r,
        }
    }
    fn vec_projection(&self, v: &Expr, other: &Expr, scalar: bool) -> Result<Expr> {
        if self.vec_equals(v, &self.vector_zero())? == Some(true) {
            return Ok(if scalar {
                self.zero()
            } else {
                self.vector_zero()
            });
        }
        let s = self.vec_py_div(&self.vec_dot(v, other)?, &self.vec_dot(v, v)?)?;
        if scalar {
            return Ok(s);
        }
        self.vec_py_mul(&s, v)
    }
    fn to_matrix(&self, v: &Expr, system: &Expr) -> Result<Matrix> {
        if is_dyadic(v) {
            return self.dyadic_to_matrix(v, system, system);
        }
        let data = self
            .base_vectors(system)
            .iter()
            .map(|u| self.vec_dot(v, u))
            .collect::<Result<Vec<_>>>()?;
        Ok(Matrix::new(3, 1, data))
    }
    fn dyadic_to_matrix(&self, d: &Expr, s1: &Expr, s2: &Expr) -> Result<Matrix> {
        let mut data = Vec::with_capacity(9);
        for i in self.base_vectors(s1) {
            for j in self.base_vectors(s2) {
                data.push(self.vec_dot(&self.vec_dot(&i, d)?, &j)?);
            }
        }
        Ok(Matrix::new(3, 3, data))
    }
    fn separate(&self, v: &Expr) -> Result<Vec<(Expr, Expr)>> {
        // SymPy keeps the order the components were added in, which a
        // node doesn't know: they are taken in the order of their bases.
        let mut comps = self.components(v)?;
        comps.sort_by(|a, b| crate::order::compare(&a.0, &b.0));
        let mut parts: Vec<(Expr, Expr)> = Vec::new();
        for (k, m) in comps {
            let sys = self.system_of(&k);
            let t = self.vec_py_mul(&k, &m)?;
            match parts.iter_mut().find(|(s, _)| *s == sys) {
                Some(p) => p.1 = self.vec_py_add(&p.1, &t)?,
                None => {
                    let z = self.vector_zero();
                    parts.push((sys, self.vec_py_add(&z, &t)?));
                }
            }
        }
        Ok(parts)
    }
}
