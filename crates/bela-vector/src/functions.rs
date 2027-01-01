//! Functions of fields: `express` in another system, `matrix_to_vector`,
//! the tests for conservative and solenoidal fields, scalar potentials and
//! their differences, and Gram-Schmidt orthogonalization.
use crate::prelude::RootContext;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{Family, family, is_base_scalar, is_base_vector, is_coordsys, is_dyadic, is_vector};
use super::{type_error, value_error};
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::matrix_data::Matrix;
use crate::order::sympy_args;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FunctionsContext {
    /// `express(expr, system, system2, variables)`: a vector, dyadic or
    /// scalar in `system` (and for the second vectors of a dyadic
    /// `system2`); with `variables`, the base scalars of other systems are
    /// rewritten in `system`'s.
    fn express(
        &self,
        e: &Expr,
        system: &Expr,
        system2: Option<&Expr>,
        variables: bool,
    ) -> Result<Expr>;
    /// `matrix_to_vector(matrix, system)`.
    fn matrix_to_vector(&self, m: &Matrix, system: &Expr) -> Result<Expr>;
    /// `is_conservative(field)`.
    fn is_conservative(&self, field: &Expr) -> Result<bool>;
    /// `is_solenoidal(field)`.
    fn is_solenoidal(&self, field: &Expr) -> Result<bool>;
    /// `scalar_potential(field, coord_sys)`.
    fn scalar_potential(&self, field: &Expr, system: &Expr) -> Result<Expr>;
    /// `scalar_potential_difference(field, coord_sys, point1, point2)`.
    fn scalar_potential_difference(
        &self,
        field: &Expr,
        system: &Expr,
        p1: &Expr,
        p2: &Expr,
    ) -> Result<Expr>;
    /// `orthogonalize(*vlist, orthonormal)`: Gram-Schmidt.
    fn orthogonalize(&self, vlist: &[Expr], orthonormal: bool) -> Result<Vec<Expr>>;
    /// Whether `e` is a vector or dyadic (`isinstance(e, BasisDependent)`).
    fn is_basis_dependent(e: &Expr) -> bool;
}

impl FunctionsContext for crate::Context {
    fn express(
        &self,
        e: &Expr,
        system: &Expr,
        system2: Option<&Expr>,
        variables: bool,
    ) -> Result<Expr> {
        if e.is_zero() || *e == self.vector_zero() {
            return Ok(e.clone());
        }
        if !is_coordsys(system) {
            return Err(type_error(
                "system should be a CoordSys3D                         instance",
            ));
        }
        let no_system2 =
            "system2 should not be provided for                                 Vectors";
        if is_vector(e) {
            if system2.is_some() {
                return Err(value_error(no_system2));
            }
            let e = if variables {
                self.subs_scalars(e, &self.systems_of_atoms(e, true), system)?
            } else {
                e.clone()
            };
            let mut out = self.vector_zero();
            for (x, part) in self.separate(&e)? {
                let t = if x != *system {
                    let (rot, _) = self.rotation_matrix(system, &x)?;
                    let m = self.matrix_multiply(&rot, &self.to_matrix(&part, &x)?, None);
                    self.matrix_to_vector(&m, system)?
                } else {
                    part
                };
                out = self.vec_py_add(&out, &t)?;
            }
            return Ok(out);
        }
        if is_dyadic(e) {
            let system2 = system2.unwrap_or(system);
            if !is_coordsys(system2) {
                return Err(type_error(
                    "system2 should be a CoordSys3D                             instance",
                ));
            }
            let mut out = self.basis_zero(Family::Dyadic);
            for (k, v) in self.components(e)? {
                let v = self.express(&v, system, None, variables)?;
                let a = self.express(&k.args()[0], system, None, variables)?;
                let b = self.express(&k.args()[1], system2, None, variables)?;
                let t = self.vec_py_mul(&v, &self.outer(&a, &b)?)?;
                out = self.vec_py_add(&out, &t)?;
            }
            return Ok(out);
        }
        if system2.is_some() {
            return Err(value_error(no_system2));
        }
        if variables {
            return self.subs_scalars(e, &self.systems_of_atoms(e, false), system);
        }
        Ok(e.clone())
    }
    fn matrix_to_vector(&self, m: &Matrix, system: &Expr) -> Result<Expr> {
        let mut out = self.vector_zero();
        for (x, v) in m.data.iter().zip(self.base_vectors(system)) {
            out = self.vec_py_add(&out, &self.vec_py_mul(x, &v)?)?;
        }
        Ok(out)
    }
    fn is_conservative(&self, field: &Expr) -> Result<bool> {
        if !is_vector(field) {
            return Err(type_error("field should be a Vector"));
        }
        let zero = self.vector_zero();
        if *field == zero {
            return Ok(true);
        }
        let c = self.curl(field, true)?;
        Ok(self.simplify(&c, Default::default())? == zero)
    }
    fn is_solenoidal(&self, field: &Expr) -> Result<bool> {
        if !is_vector(field) {
            return Err(type_error("field should be a Vector"));
        }
        if *field == self.vector_zero() {
            return Ok(true);
        }
        let d = self.divergence(field, true)?;
        Ok(self.simplify(&d, Default::default())?.is_zero())
    }
    fn scalar_potential(&self, field: &Expr, system: &Expr) -> Result<Expr> {
        if !self.is_conservative(field)? {
            return Err(value_error("Field is not conservative"));
        }
        if *field == self.vector_zero() {
            return Ok(self.zero());
        }
        if !is_coordsys(system) {
            return Err(type_error("coord_sys must be a CoordSys3D"));
        }
        let field = self.express(field, system, None, true)?;
        let dims = self.base_vectors(system);
        let scalars = self.base_scalars(system);
        // A component of the gradient is the partial derivative divided by
        // the Lame coefficient of its coordinate.
        let lame = self.lame_coefficients(system)?;
        let partial = |i: usize| -> Result<Expr> {
            let component = self.vec_dot(&field, &dims[i])?;
            if lame[i].is_one() {
                return Ok(component);
            }
            self.expand(&self.mul_(vec![lame[i].clone(), component]))
        };
        let mut f = self.integrate_poly(&partial(0)?, &scalars[0])?;
        for i in 1..3 {
            let pd = self.diff1(&f, &scalars[i])?;
            let pd = self.sub_(&partial(i)?, &pd);
            f = self.add_(vec![f, self.integrate_poly(&pd, &scalars[i])?]);
        }
        Ok(f)
    }
    fn scalar_potential_difference(
        &self,
        field: &Expr,
        system: &Expr,
        p1: &Expr,
        p2: &Expr,
    ) -> Result<Expr> {
        if !is_coordsys(system) {
            return Err(type_error("coord_sys must be a CoordSys3D"));
        }
        let f = if is_vector(field) {
            self.scalar_potential(field, system)?
        } else {
            field.clone()
        };
        let origin = self.sys_origin(system);
        let at = |p: &Expr| -> Result<Expr> {
            let pos = self.express(&self.point_position_wrt(p, &origin)?, system, None, true)?;
            let mut v = f.clone();
            for (x, s) in self
                .base_vectors(system)
                .iter()
                .zip(self.base_scalars(system))
            {
                v = self.subs_(&v, &s, &self.vec_dot(x, &pos)?)?;
            }
            Ok(v)
        };
        Ok(self.sub_(&at(p2)?, &at(p1)?))
    }
    fn orthogonalize(&self, vlist: &[Expr], orthonormal: bool) -> Result<Vec<Expr>> {
        if !vlist.iter().all(is_vector) {
            return Err(type_error("Each element must be of Type Vector"));
        }
        let zero = self.vector_zero();
        let mut out: Vec<Expr> = Vec::with_capacity(vlist.len());
        for (i, v) in vlist.iter().enumerate() {
            let mut term = v.clone();
            for o in &out[..i] {
                term = self.vec_py_sub(&term, &self.vec_projection(o, v, false)?)?;
            }
            if self.vec_equals(&term, &zero)? == Some(true) {
                return Err(value_error("Vector set not linearly independent"));
            }
            out.push(term);
        }
        if orthonormal {
            out = out
                .iter()
                .map(|v| self.vec_normalize(v))
                .collect::<Result<_>>()?;
        }
        Ok(out)
    }
    fn is_basis_dependent(e: &Expr) -> bool {
        family(e).is_some()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FunctionsContextInternal {
    /// The systems of the base scalars (and, with `vectors`, base vectors)
    /// anywhere in `e` (`{x.system for x in e.atoms(...)}`).
    fn systems_of_atoms(&self, e: &Expr, vectors: bool) -> Vec<Expr>;
    /// `e.subs(f.scalar_map(system))` for each system `f` of `systems`
    /// other than `system`.
    fn subs_scalars(&self, e: &Expr, systems: &[Expr], system: &Expr) -> Result<Expr>;
    /// The antiderivative of `f` in `x` for a polynomial in `x` (bela has
    /// no general `integrate` yet).
    fn integrate_poly(&self, f: &Expr, x: &Expr) -> Result<Expr>;
}

impl FunctionsContextInternal for crate::Context {
    fn systems_of_atoms(&self, e: &Expr, vectors: bool) -> Vec<Expr> {
        let mut out: Vec<Expr> = Vec::new();
        let mut stack = vec![e.clone()];
        let mut seen = crate::hash::ExprSet::default();
        while let Some(n) = stack.pop() {
            if !seen.insert(n.clone()) {
                continue;
            }
            if is_base_scalar(&n) || (vectors && is_base_vector(&n)) {
                let s = self.system_of(&n);
                if !out.contains(&s) {
                    out.push(s);
                }
            }
            stack.extend(sympy_args(&n));
        }
        out
    }
    fn subs_scalars(&self, e: &Expr, systems: &[Expr], system: &Expr) -> Result<Expr> {
        let mut e = e.clone();
        for f in systems.iter().filter(|f| *f != system) {
            for (old, new) in self.scalar_map(f, system)? {
                e = self.subs_(&e, &old, &new)?;
            }
        }
        Ok(e)
    }
    fn integrate_poly(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        if !super::contains(f, x) {
            return Ok(self.mul_(vec![f.clone(), x.clone()]));
        }
        let unsupported = || Error::NotImplemented(format!("integrate({f}, {x})"));
        let p = self
            .poly_new(f, std::slice::from_ref(x), None)
            .map_err(|_| unsupported())?;
        let p = self.poly_integrate(&p, 0, 1).map_err(|_| unsupported())?;
        Ok(self.poly_as_expr(&p))
    }
}
