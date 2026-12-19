//! The Lie derivative and covariant derivatives along vector fields.

use super::util::{as_index, tuple_items};
use super::{Dg, Role, Slot, value_error};
use crate::error::{Error, Result};
use crate::expr::Expr;

impl Dg<'_> {
    fn check_vector_field(&self, v: &Expr, msg: &str) -> Result<()> {
        if self.contravariant_order(v, false)? != 1 || self.covariant_order(v, false)? != 0 {
            return Err(value_error(msg));
        }
        Ok(())
    }

    /// `LieDerivative(v, expr)`: the derivative of a scalar field, the
    /// commutator with a vector field, an unevaluated node for a form.
    pub fn lie_derivative(&self, v: &Expr, expr: &Expr) -> Result<Expr> {
        let form_order = self.covariant_order(expr, false)?;
        self.check_vector_field(
            v,
            "Lie derivatives are defined only with respect to vector fields. \
             The supplied argument was not a vector field.",
        )?;
        if form_order > 0 {
            return self.node(Role::LieDerivative, &[v.clone(), expr.clone()]);
        }
        if !self.atoms(expr, Role::BaseVectorField).is_empty() {
            return self.commutator(v, expr);
        }
        self.rcall(v, &[Some(expr.clone())])
    }

    /// `L(*args)` for the Lie derivative of a form.
    pub(crate) fn call_lie_derivative(&self, l: &Expr, args: &[Slot]) -> Result<Expr> {
        let (v, expr) = (&l.args()[0], &l.args()[1]);
        let lead = self.call(v, &[Some(self.call(expr, args)?)])?;
        let mut rest = vec![];
        for i in 0..args.len() {
            let mut factors = vec![];
            for (j, a) in args.iter().enumerate() {
                let a = a
                    .clone()
                    .ok_or_else(|| Error::Type("None in a product".into()))?;
                factors.push(if i == j { self.commutator(v, &a)? } else { a });
            }
            rest.push(self.c.mul(factors)?);
        }
        self.c.sub(&lead, &self.c.add(rest)?)
    }

    /// `CovarDerivativeOp(wrt, christoffel)`'s checks, then the node.
    pub fn covar_derivative_op(&self, wrt: &Expr, christoffel: &Expr) -> Result<Expr> {
        let vectors = self.atoms(wrt, Role::BaseVectorField);
        if vectors.iter().any(|v| v.args()[0] != vectors[0].args()[0]) {
            return Err(Error::NotImplemented(String::new()));
        }
        self.check_vector_field(
            wrt,
            "Covariant derivatives are defined only with respect to vector fields. \
             The supplied argument was not a vector field.",
        )?;
        self.node(Role::CovarDerivativeOp, &[wrt.clone(), christoffel.clone()])
    }

    /// `christoffel[k, i, j]` of an `ImmutableDenseNDimArray` node.
    fn christoffel(&self, array: &Expr, k: usize, i: usize, j: usize) -> Result<Expr> {
        let flat = tuple_items(&array.args()[0])?;
        let shape = tuple_items(&array.args()[1])?
            .iter()
            .map(as_index)
            .collect::<Result<Vec<_>>>()?;
        let [_, n1, n2] = shape[..] else {
            return Err(value_error("Wrong number of array axes"));
        };
        flat.get((k * n1 + i) * n2 + j)
            .cloned()
            .ok_or_else(|| Error::Index("index out of range".into()))
    }

    /// `BaseCovarDerivativeOp(cs, index, christoffel)(field)`.
    pub(crate) fn call_base_covar_op(&self, op: &Expr, field: &Expr) -> Result<Expr> {
        if self.covariant_order(field, false)? != 0 {
            return Err(Error::NotImplemented(String::new()));
        }
        let (cs, index, christoffel) = (&op.args()[0], as_index(&op.args()[1])?, &op.args()[2]);
        let field = self.vectors_in_basis(field, cs)?;
        let wrt_vector = self.base_field(cs, Role::BaseVectorField, index)?;
        let wrt_scalar = self.base_field(cs, Role::BaseScalarField, index)?;
        let vectors = self.atoms(&field, Role::BaseVectorField);

        // Replace the vectors by functions to differentiate.
        let d_funcs = (0..vectors.len())
            .map(|i| self.apply_undefined(&format!("_#_{i}"), &wrt_scalar))
            .collect::<Result<Vec<_>>>()?;
        let d_result = self.subs_zip(&field, &vectors, &d_funcs)?;
        let d_result = self.call_vector_field(&wrt_vector, Some(&d_result))?;

        // Back to the vectors.
        let d_result = self.subs_zip(&d_result, &d_funcs, &vectors)?;

        // The derivatives of the vectors, from the Christoffel symbols.
        let mut derivs = vec![];
        for v in &vectors {
            let (v_cs, v_index) = self.field_parts(v)?;
            let mut terms = vec![];
            for k in 0..self.dim(&v_cs)? {
                let base = self.base_field(&v_cs, Role::BaseVectorField, k)?;
                terms.push(self.mul2(&self.christoffel(christoffel, k, index, v_index)?, &base)?);
            }
            derivs.push(self.c.add(terms)?);
        }
        let to_subs = d_funcs
            .iter()
            .map(|d| self.call_vector_field(&wrt_vector, Some(d)))
            .collect::<Result<Vec<_>>>()?;
        let result = self.subs_zip(&d_result, &to_subs, &derivs)?;
        let result = self.subs_zip(&result, &d_funcs, &vectors)?;
        self.c.doit(&result)
    }

    /// `CovarDerivativeOp(wrt, christoffel)(field)`: `wrt` with its base
    /// vectors replaced by the base covariant derivatives, applied.
    pub(crate) fn call_covar_op(&self, op: &Expr, args: &[Slot]) -> Result<Expr> {
        let (wrt, christoffel) = (&op.args()[0], &op.args()[1]);
        let vectors = self.atoms(wrt, Role::BaseVectorField);
        let ops = vectors
            .iter()
            .map(|v| {
                self.node(
                    Role::BaseCovarDerivativeOp,
                    &[
                        v.args()[0].clone(),
                        v.args()[1].clone(),
                        christoffel.clone(),
                    ],
                )
            })
            .collect::<Result<Vec<_>>>()?;
        self.rcall(&self.subs_zip(wrt, &vectors, &ops)?, args)
    }
}
