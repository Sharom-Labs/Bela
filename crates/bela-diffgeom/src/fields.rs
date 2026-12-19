//! The base fields of a coordinate system: a base scalar field gives a
//! coordinate of a point, a base vector field differentiates a scalar
//! field along a coordinate.

use super::util::as_index;
use super::{Dg, Role, Slot, value_error};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// `jac[i, j]` of a Jacobian: a base field whose index exceeds its chart's
/// dimension has no entry, SymPy's `IndexError`.
fn entry(jac: &[Vec<Expr>], i: usize, j: usize) -> Result<&Expr> {
    jac.get(i)
        .and_then(|row| row.get(j))
        .ok_or_else(|| Error::Index(format!("Index out of range: a[{i}, {j}]")))
}

impl Dg<'_> {
    /// `BaseScalarField(cs, index)` and `BaseVectorField(cs, index)`.
    pub fn coord_field(&self, class: Role, cs: &Expr, index: &Expr) -> Result<Expr> {
        self.node(class, &[cs.clone(), index.clone()])
    }

    /// The coordinate system and index of a base field.
    pub(crate) fn field_parts(&self, f: &Expr) -> Result<(Expr, usize)> {
        Ok((f.args()[0].clone(), as_index(&f.args()[1])?))
    }

    /// `field(*args)` for a base scalar field: the coordinate of a point;
    /// anything else gives the field itself.
    pub(crate) fn call_scalar_field(&self, field: &Expr, args: &[Slot]) -> Result<Expr> {
        let [Some(point)] = args else {
            return Ok(field.clone());
        };
        if !self.is(point, Role::Point) {
            return Ok(field.clone());
        }
        let (cs, i) = self.field_parts(field)?;
        let coords = self.point_coords(point, Some(&cs))?;
        // simplify for the trigonometric expressions, doit for the Subs.
        self.c.doit(&self.simplify(&coords[i])?)
    }

    /// `v(scalar_field)` for a base vector field: the directional
    /// derivative; `ValueError` for a field that isn't scalar.
    pub(crate) fn call_vector_field(&self, v: &Expr, scalar_field: Option<&Expr>) -> Result<Expr> {
        if let Some(f) = scalar_field {
            if self.covariant_order(f, false)? != 0 || self.contravariant_order(f, false)? != 0 {
                return Err(value_error(
                    "Only scalar fields can be supplied as arguments to vector fields.",
                ));
            }
        }
        let Some(f) = scalar_field else {
            return Ok(v.clone());
        };
        let (cs, index) = self.field_parts(v)?;
        let base_scalars = self.atoms(f, Role::BaseScalarField);

        // Differentiate with the base scalars as functions of a dummy:
        // e_x(x + r**2) -> e_x(x) + 2*r*e_x(r)
        // SymPy uses the coordinate system's own `_dummy` (one `Dummy()`
        // per CoordSystem), so applying the same field twice differentiates
        // with respect to the same variable, and the chain-rule `Subs` it
        // leaves are identical (BaseCovarDerivativeOp substitutes them).
        let d_var = self.coord_sys_dummy(&cs)?;
        let d_funcs = (0..base_scalars.len())
            .map(|i| self.apply_undefined(&format!("_#_{i}"), &d_var))
            .collect::<Result<Vec<_>>>()?;
        let d_result = self.subs_zip(f, &base_scalars, &d_funcs)?;
        let d_result = self.diff(&d_result, &d_var)?;

        // The derivatives of the base scalars, from the Jacobians:
        // e_x(x) -> 1, e_x(r) -> cos(atan2(x, y))
        let coords = self.coord_symbols(&cs)?;
        let d_funcs_deriv = d_funcs
            .iter()
            .map(|g| self.diff(g, &d_var))
            .collect::<Result<Vec<_>>>()?;
        let mut d_funcs_deriv_sub = vec![];
        for b in &base_scalars {
            let (b_cs, b_index) = self.field_parts(b)?;
            let jac = self.jacobian(&cs, &b_cs, Some(&coords))?;
            d_funcs_deriv_sub.push(entry(&jac, b_index, index)?.clone());
        }
        let d_result = self.subs_zip(&d_result, &d_funcs_deriv, &d_funcs_deriv_sub)?;

        // Back to the fields.
        let result = self.subs_zip(&d_result, &d_funcs, &base_scalars)?;
        let fields = self.base_fields(&cs, Role::BaseScalarField)?;
        let result = self.subs_zip(&result, &coords, &fields)?;
        self.c.doit(&result)
    }

    /// `vectors_in_basis(expr, to_sys)`: `expr` with its base vectors
    /// written in the basis of `to_sys` (their coefficients stay in the old
    /// systems).
    pub fn vectors_in_basis(&self, expr: &Expr, to_sys: &Expr) -> Result<Expr> {
        let vectors = self.atoms(expr, Role::BaseVectorField);
        let to_vectors = self.base_fields(to_sys, Role::BaseVectorField)?;
        let mut new_vectors = vec![];
        for v in &vectors {
            let (cs, index) = self.field_parts(v)?;
            let fields = self.base_fields(&cs, Role::BaseScalarField)?;
            let jac = self.jacobian(&cs, to_sys, Some(&fields))?;
            // (jac.T * Matrix(to_vectors))[index]
            let mut terms = vec![];
            for (k, w) in to_vectors.iter().enumerate() {
                terms.push(self.mul2(entry(&jac, k, index)?, w)?);
            }
            new_vectors.push(self.c.add(terms)?);
        }
        self.subs_zip(expr, &vectors, &new_vectors)
    }
}
