//! The contravariant (vector) and covariant (form) orders of a field
//! expression.

use super::{Dg, Role, value_error};
use crate::error::Result;
use crate::expr::{Expr, Node};

/// Which order: of vector fields or of forms.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Contravariant,
    Covariant,
}

impl Dg<'_> {
    /// `contravariant_order(e)`: 0 for a scalar field, 1 for a vector
    /// field, `n` for a tensor product of `n` vector fields. With `strict`,
    /// -1 for an expression with nothing of this module.
    pub fn contravariant_order(&self, e: &Expr, strict: bool) -> Result<i64> {
        self.order(e, Kind::Contravariant, strict)
    }

    /// `covariant_order(e)`: 0 for a scalar field, `n` for an `n`-form.
    pub fn covariant_order(&self, e: &Expr, strict: bool) -> Result<i64> {
        self.order(e, Kind::Covariant, strict)
    }

    /// The total order (covariant plus contravariant).
    pub(crate) fn total_order(&self, e: &Expr) -> Result<i64> {
        Ok(self.covariant_order(e, false)? + self.contravariant_order(e, false)?)
    }

    fn order(&self, e: &Expr, kind: Kind, strict: bool) -> Result<i64> {
        let (fields, what) = match kind {
            Kind::Contravariant => ("contravariant fields", "vector"),
            Kind::Covariant => ("form fields", "form"),
        };
        match e.node() {
            Node::Add(args) => {
                let orders = args
                    .iter()
                    .map(|a| self.order(a, kind, false))
                    .collect::<Result<Vec<_>>>()?;
                if orders.iter().any(|o| *o != orders[0]) {
                    return Err(value_error(format!(
                        "Misformed expression containing {fields} of varying order."
                    )));
                }
                return Ok(orders[0]);
            }
            Node::Mul(args) => {
                let mut nonzero = vec![];
                for a in args.iter() {
                    let o = self.order(a, kind, false)?;
                    if o != 0 {
                        nonzero.push(o);
                    }
                }
                if nonzero.len() > 1 {
                    let what = if kind == Kind::Contravariant {
                        "vectors"
                    } else {
                        "forms"
                    };
                    return Err(value_error(format!(
                        "Misformed expression containing multiplication between {what}."
                    )));
                }
                return Ok(nonzero.first().copied().unwrap_or(0));
            }
            Node::Pow([base, exp]) => {
                // SymPy checks the covariant order for both kinds.
                if self.covariant_order(base, false)? != 0 || self.covariant_order(exp, false)? != 0
                {
                    return Err(value_error(format!(
                        "Misformed expression containing a power of a {what}."
                    )));
                }
                return Ok(0);
            }
            _ => {}
        }
        match (self.role(e), kind) {
            (Some(Role::BaseVectorField), Kind::Contravariant) => return Ok(1),
            (Some(Role::Differential), Kind::Covariant) => {
                return Ok(self.order(&e.args()[0], kind, false)? + 1);
            }
            (Some(r), _) if r.is_tensor_product() => {
                let mut sum = 0;
                for a in e.args() {
                    sum += self.order(a, kind, false)?;
                }
                return Ok(sum);
            }
            _ => {}
        }
        if !strict || !self.atoms(e, Role::BaseScalarField).is_empty() {
            Ok(0)
        } else {
            Ok(-1)
        }
    }
}
