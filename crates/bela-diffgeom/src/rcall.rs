//! Calling fields: `field(*args)` for each callable class, and SymPy's
//! `rcall`, which calls the callable nodes of a tree and rebuilds the rest.

use super::util::filled;
use super::{Dg, Role, Slot};
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};

impl Dg<'_> {
    /// `e(*args)` for a callable node of this module; `TypeError` for
    /// anything else (a `Mul` isn't callable).
    pub fn call(&self, e: &Expr, args: &[Slot]) -> Result<Expr> {
        let one = || -> Result<Option<&Expr>> {
            match args {
                [a] => Ok(a.as_ref()),
                _ => Err(Error::Type(format!(
                    "__call__() takes 2 positional arguments but {} were given",
                    args.len() + 1
                ))),
            }
        };
        match self.role(e) {
            Some(Role::BaseScalarField) => self.call_scalar_field(e, args),
            Some(Role::BaseVectorField) => self.call_vector_field(e, one()?),
            Some(Role::Commutator) => self.call_commutator(e, args),
            Some(Role::Differential) => self.call_differential(e, args),
            Some(Role::TensorProduct) => self.call_tensor_product(e, args),
            Some(Role::WedgeProduct) => self.call_wedge_product(e, args),
            Some(Role::LieDerivative) => self.call_lie_derivative(e, args),
            Some(Role::BaseCovarDerivativeOp) => {
                self.call_base_covar_op(e, filled(&one()?.cloned())?)
            }
            Some(Role::CovarDerivativeOp) => self.call_covar_op(e, args),
            _ => Err(Error::Type(format!(
                "'{}' object is not callable",
                crate::order::class_name(e)
            ))),
        }
    }

    /// `e.rcall(*args)`: a callable node is called on `args`, a symbol
    /// stays as it is, any other node is rebuilt from its arguments with
    /// the call applied to them.
    pub fn rcall(&self, e: &Expr, args: &[Slot]) -> Result<Expr> {
        if self.role(e).is_some_and(Role::is_callable) {
            return self.call(e, args);
        }
        if matches!(e.node(), Node::Symbol(_)) || e.args().is_empty() {
            return Ok(e.clone());
        }
        let new = e
            .args()
            .iter()
            .map(|a| self.rcall(a, args))
            .collect::<Result<Vec<_>>>()?;
        if new.as_slice() == e.args() {
            return Ok(e.clone());
        }
        self.c.rebuild(e.node(), new)
    }
}
