//! The refine handlers of the matrix classes: `refine_MatMul`,
//! `refine_Inverse`, `refine_Transpose`, `refine_Determinant`
//! (`sympy/matrices/expressions/`) and `refine_matrixelement`
//! (`sympy/assumptions/refine.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::ask::Asker;
use crate::Result;
use crate::error::Error;
use crate::expr::Expr;
use crate::predicate::Pred;
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::class;
use bela_matrices::expressions::is_matrix;
use bela_matrices::expressions::{self as mx};

impl Asker<'_> {
    fn holds(&self, p: Pred, e: &Expr) -> Result<bool> {
        Ok(self.askp(p, e)? == Some(true))
    }

    /// The standalone MatrixElement refinement, after unpacking its arguments.
    pub(super) fn refine_matrixelement(&self, e: &Expr) -> Result<Option<Expr>> {
        let c = self.ctx;
        let a = e.args();
        let (m, i, j) = (&a[0], &a[1], &a[2]);
        if !self.holds(Pred::Symmetric, m)? {
            return Ok(None);
        }
        Ok(Some(if c.could_extract_minus_sign(&c.sub_(i, j)) {
            e.clone()
        } else {
            // `MatrixElement(matrix, j, i)` checks the swapped indices.
            bela_matrices::expressions::matexpr::element(c, m, j, i)?
        }))
    }

    /// The refine handler of a matrix class, if it has one.
    pub(super) fn refine_matrix(&self, e: &Expr) -> Result<Option<Expr>> {
        let Some(kind) = class(e) else {
            return Ok(None);
        };
        self.refine_matrix_kind(e, kind)
    }

    /// Apply the selected standalone matrix refinement, without recursively
    /// refining the arguments or choosing a handler from the input's class.
    pub(super) fn refine_matrix_kind(&self, e: &Expr, kind: MatClass) -> Result<Option<Expr>> {
        let c = self.ctx;
        let a = e.args();
        let arg = || -> Result<&Expr> {
            if matches!(
                class(e),
                Some(
                    MatClass::Inverse
                        | MatClass::Transpose
                        | MatClass::Adjoint
                        | MatClass::Determinant
                        | MatClass::Permanent
                        | MatClass::Trace
                )
            ) && let Some(arg) = a.first()
            {
                return Ok(arg);
            }
            Err(Error::Attribute(format!(
                "'{}' object has no attribute 'arg'",
                crate::order::class_name(e)
            )))
        };
        Ok(Some(match kind {
            MatClass::MatMul => {
                let (mats, mut newargs): (Vec<Expr>, Vec<Expr>) =
                    a.iter().cloned().partition(is_matrix);
                let mut last = mats
                    .first()
                    .ok_or_else(|| Error::Index("list index out of range".into()))?
                    .clone();
                let mut changed = false;
                for arg in &mats[1..] {
                    let identity = || mx::special::identity(c, &mx::shape(arg)?.0);
                    let cancels = (*arg == mx::doit::transpose(&last)?
                        && (self.holds(Pred::Orthogonal, &last)?
                            || self.holds(Pred::Orthogonal, arg)?))
                        || (*arg == mx::doit::adjoint(&last)?
                            && (self.holds(Pred::Unitary, &last)?
                                || self.holds(Pred::Unitary, arg)?));
                    if cancels {
                        changed = true;
                        last = identity()?;
                    } else {
                        newargs.push(last);
                        last = arg.clone();
                    }
                }
                if !changed {
                    e.clone()
                } else if newargs.is_empty() {
                    last
                } else {
                    newargs.push(last);
                    mx::matmul::new_evaluated(c, newargs)?
                }
            }
            MatClass::Inverse => {
                if class(e) != Some(MatClass::Inverse) {
                    return Ok(Some(e.clone()));
                }
                // These predicates survive inversion. Query the inverse so
                // explicit facts about it are not lost; the handlers can also
                // infer them from the argument.
                if self.holds(Pred::Orthogonal, e)? {
                    mx::doit::transpose(arg()?)?
                } else if self.holds(Pred::Unitary, e)? {
                    mx::doit::adjoint(arg()?)?
                } else if self.holds(Pred::Singular, e)? {
                    return Err(Error::InvalidArgument(format!(
                        "Inverse of singular matrix {}",
                        arg()?
                    )));
                } else {
                    e.clone()
                }
            }
            MatClass::Transpose => {
                if self.holds(Pred::Symmetric, e)? {
                    arg()?.clone()
                } else {
                    e.clone()
                }
            }
            MatClass::Determinant => {
                let arg = arg()?;
                // Orthogonal determinants are ±1, not necessarily +1.
                if self.holds(Pred::Singular, arg)? {
                    c.zero()
                } else if self.holds(Pred::UnitTriangular, arg)? {
                    c.one()
                } else {
                    e.clone()
                }
            }
            MatClass::MatrixElement => return self.refine_matrixelement(e),
            _ => return Ok(None),
        }))
    }
}
