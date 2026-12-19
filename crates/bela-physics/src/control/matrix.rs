//! Transfer-function matrix reconstruction and expression-valued entries.
use super::ControlClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::atomic::{AtomicI64, Ordering};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
static NEXT_INSTANCE: AtomicI64 = AtomicI64::new(0);
use crate::{Context, Error, Expr, Node, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlMatrixContext {
    fn control_matrix_of(&self, e: &Expr) -> Result<Expr>;
}

impl ControlMatrixContext for crate::Context {
    fn control_matrix_of(&self, e: &Expr) -> Result<Expr> {
        self.check_owned(e)?;
        if !matches!(
            e.node(),
            Node::Compound(crate::control::head::TRANSFER_FUNCTION_MATRIX, _)
        ) {
            return Err(Error::Type("Expected a TransferFunctionMatrix".into()));
        }
        let rows = e.args()[0].args();
        let cols = rows[0].args().len();
        let entries = rows
            .iter()
            .flat_map(|r| r.args())
            .map(|v| self.control_to_expr(v))
            .collect::<Result<Vec<_>>>()?;
        bela_core::matrix_node::new(self, rows.len(), cols, entries)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlMatrixContextInternal {
    fn control_tfm_new(&self, args: Vec<Expr>) -> Result<Expr>;
    fn control_tfm_from_matrix(&self, mat: &Expr, var: &Expr) -> Result<Expr>;
    fn control_tfm_simplify(&self, e: &Expr) -> Result<Expr>;
}

impl ControlMatrixContextInternal for crate::Context {
    fn control_tfm_new(&self, args: Vec<Expr>) -> Result<Expr> {
        if args.len() != 1 {
            return Err(Error::Type(
                "TransferFunctionMatrix requires one argument".into(),
            ));
        }
        let rows = args[0].args();
        let first = rows
            .first()
            .and_then(|r| r.args().first())
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        let var = self.control_var(first)?;
        let cols = rows[0].args().len();
        for row in rows {
            for element in row.args() {
                if !matches!(
                    element.node(),
                    Node::Compound(
                        crate::control::head::TRANSFER_FUNCTION
                            | crate::control::head::PID_CONTROLLER
                            | crate::control::head::SERIES
                            | crate::control::head::PARALLEL
                            | crate::control::head::FEEDBACK
                            | crate::control::head::SISO,
                        _
                    )
                ) {
                    return Err(Error::Type(
                        "Each element is expected to be of type `SISOLinearTimeInvariant`.".into(),
                    ));
                }
                if self.control_var(element)? != var {
                    return Err(Error::InvalidArgument("Conflicting value(s) found for `var`. All TransferFunction instances in TransferFunctionMatrix should use the same complex variable in Laplace domain.".into()));
                }
            }
        }
        if rows.iter().any(|r| r.args().len() != cols) {
            return Err(Error::InvalidArgument("mismatched dimensions".into()));
        }
        let mut raw = args;
        raw.push(self.int(NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed)));
        Ok(self.intern_physics(Node::Compound(
            crate::control::head::TRANSFER_FUNCTION_MATRIX,
            raw.into(),
        )))
    }
    fn control_tfm_from_matrix(&self, mat: &Expr, var: &Expr) -> Result<Expr> {
        let mat = bela_core::matrix_node::to_matrix(mat)?;
        let mut rows = Vec::new();
        for i in 0..mat.rows {
            let mut row = Vec::new();
            for j in 0..mat.cols {
                let (num, den) = self.as_numer_denom(&mat.data[i * mat.cols + j]);
                row.push(self.control_new(C::TransferFunction, vec![num, den, var.clone()])?);
            }
            rows.push(self.tuple_(row));
        }
        self.control_new(C::TransferFunctionMatrix, vec![self.tuple_(rows)])
    }
    fn control_tfm_simplify(&self, e: &Expr) -> Result<Expr> {
        let var = self.control_var(e)?.clone();
        let matrix = self.control_matrix_of(e)?;
        let mut mat = bela_core::matrix_node::to_matrix(&matrix)?;
        let opts = bela_polytools::options::PolyOpts {
            expand: false,
            ..Default::default()
        };
        for v in &mut mat.data {
            *v = self.cancel_opts(v, &opts)?;
        }
        self.control_tfm_from_matrix(&bela_core::matrix_node::from_matrix(self, &mat), &var)
    }
}

/// The immutable matrix constructor used by control view codecs. Runtime
/// constructors remain virtual; this is the canonical owned C representation.
pub fn immutable_rows(ctx: &Context, rows: Vec<Vec<Expr>>) -> Result<Expr> {
    let n = rows.len();
    let m = rows.first().map_or(0, Vec::len);
    if rows.iter().any(|row| row.len() != m) {
        return Err(Error::InvalidArgument("mismatched dimensions".into()));
    }
    bela_core::matrix_node::new(ctx, n, m, rows.into_iter().flatten().collect())
}
