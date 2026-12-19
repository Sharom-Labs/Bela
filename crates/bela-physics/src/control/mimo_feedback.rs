//! Pure native MIMO feedback for rebuild/doit.
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Node, Result};
use bela_core::matrix_node as immutable;
use bela_matrix::prelude::DmContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlMimoFeedbackContext {
    fn control_mimo_feedback_from_validated_args(&self, args: Vec<Expr>) -> Result<Expr>;
    /// `MIMOFeedback.sensitivity` of the expression matrices `m1` and `m2`
    /// of `sys1.doit()` and `sys2.doit()`: `(eye(num_inputs) -
    /// sign*m1*m2).inv()`, with Python's matrix arithmetic.
    fn control_mimo_sensitivity_of(&self, m1: &Matrix, m2: &Matrix, sign: &Expr) -> Result<Matrix>;
    /// `MIMOFeedback(sys1, sys2, sign).sensitivity`.
    fn control_mimo_sensitivity(&self, e: &Expr) -> Result<Matrix>;
    /// `MIMOFeedback.doit(cancel, expand)` from the expression matrices
    /// (see [`Context::control_mimo_sensitivity_of`]):
    /// `_to_TFM(sensitivity * m1, var)`, simplified when `cancel` and
    /// expanded when `expand`.
    fn control_mimo_feedback_eval_of(
        &self,
        m1: &Matrix,
        m2: &Matrix,
        sign: &Expr,
        var: &Expr,
        cancel: bool,
        expand: bool,
    ) -> Result<Expr>;
    /// `MIMOFeedback(sys1, sys2, sign).doit(cancel, expand)`.
    fn control_mimo_feedback_eval(&self, e: &Expr, cancel: bool, expand: bool) -> Result<Expr>;
}

impl ControlMimoFeedbackContext for crate::Context {
    fn control_mimo_feedback_from_validated_args(&self, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        if args.len() != 3 {
            return Err(Error::Type("MIMOFeedback requires sys1, sys2, sign".into()));
        }
        Ok(self.intern_physics(Node::Compound(
            crate::control::head::MIMO_FEEDBACK,
            args.into(),
        )))
    }
    fn control_mimo_sensitivity_of(&self, m1: &Matrix, m2: &Matrix, sign: &Expr) -> Result<Matrix> {
        let loop_ = self.control_checked_mul(&self.matrix_scalar_mul(m1, sign, true), m2)?;
        let eye = Matrix::eye(self, m1.cols);
        if (eye.rows, eye.cols) != (loop_.rows, loop_.cols) {
            // `eye - X` is `eye + (-X)`.
            return Err(Error::Shape(format!(
                "Matrix size mismatch: ({}, {}) + ({}, {}).",
                eye.rows, eye.cols, loop_.rows, loop_.cols
            )));
        }
        Ok(self.matrix_inv(&self.matrix_sub(&eye, &loop_))?)
    }
    fn control_mimo_sensitivity(&self, e: &Expr) -> Result<Matrix> {
        let a = e.args();
        let m1 = self.control_expr_matrix(&a[0])?;
        let m2 = self.control_expr_matrix(&a[1])?;
        self.control_mimo_sensitivity_of(&m1, &m2, &a[2])
    }
    fn control_mimo_feedback_eval_of(
        &self,
        m1: &Matrix,
        m2: &Matrix,
        sign: &Expr,
        var: &Expr,
        cancel: bool,
        expand: bool,
    ) -> Result<Expr> {
        let sensitivity = self.control_mimo_sensitivity_of(m1, m2, sign)?;
        let mat = immutable::from_matrix(self, &self.control_checked_mul(&sensitivity, m1)?);
        let mut value = self.control_tfm_from_rational(&mat, var)?;
        if cancel {
            value = self.control_tfm_op(&value, super::TfmOp::Simplify)?;
        }
        if expand {
            value = self.control_tfm_op(&value, super::TfmOp::Expand)?;
        }
        Ok(value)
    }
    fn control_mimo_feedback_eval(&self, e: &Expr, cancel: bool, expand: bool) -> Result<Expr> {
        let a = e.args();
        let m1 = self.control_expr_matrix(&a[0])?;
        let m2 = self.control_expr_matrix(&a[1])?;
        let var = self.control_var(e)?.clone();
        self.control_mimo_feedback_eval_of(&m1, &m2, &a[2], &var, cancel, expand)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlMimoFeedbackContextInternal {
    fn control_loop_matrix(&self, args: &[Expr], inputs: bool) -> Result<Expr>;
    fn control_mimo_feedback_new(&self, args: Vec<Expr>) -> Result<Expr>;
    /// `sys.doit()._expr_mat` of a MIMO system.
    fn control_expr_matrix(&self, sys: &Expr) -> Result<Matrix>;
    /// `a * b` of matrices, with SymPy's `ShapeError`.
    fn control_checked_mul(&self, a: &Matrix, b: &Matrix) -> Result<Matrix>;
    fn control_mimo_feedback_doit(&self, e: &Expr) -> Result<Expr>;
}

impl ControlMimoFeedbackContextInternal for crate::Context {
    fn control_loop_matrix(&self, args: &[Expr], inputs: bool) -> Result<Expr> {
        let counts = self.control_signal_counts(&args[0])?;
        let size = if inputs { counts.0 } else { counts.1 };
        let identity = bela_core::matrix_node::from_matrix(
            self,
            &crate::matrix_data::Matrix::eye(self, size),
        );
        let ma = self.control_matrix_of(&self.doit(&args[0])?)?;
        let mb = self.control_matrix_of(&self.doit(&args[1])?)?;
        let negsign = self.neg_(&args[2]);
        let product =
            bela_matrices::expressions::matmul::new_evaluated(self, vec![negsign, ma, mb])?;
        bela_matrices::expressions::matadd::new_evaluated(self, vec![identity, product])
    }
    fn control_mimo_feedback_new(&self, args: Vec<Expr>) -> Result<Expr> {
        if args.len() != 3 {
            return Err(Error::Type("MIMOFeedback requires sys1, sys2, sign".into()));
        }
        for (i, n) in [(0, "sys1"), (1, "sys2")] {
            if !matches!(
                args[i].node(),
                Node::Compound(
                    crate::control::head::TRANSFER_FUNCTION_MATRIX
                        | crate::control::head::MIMO_SERIES,
                    _
                )
            ) {
                return Err(Error::Type(format!(
                    "Unsupported type for `{n}` in MIMO Feedback."
                )));
            }
        }
        let a = self.control_signal_counts(&args[0])?;
        let b = self.control_signal_counts(&args[1])?;
        if a.0 != b.1 || a.1 != b.0 {
            return Err(Error::InvalidArgument(
                "Product of `sys1` and `sys2` must yield a square matrix.".into(),
            ));
        }
        if args[2] != self.one() && args[2] != self.int(-1) {
            return Err(Error::InvalidArgument("Unsupported type for feedback. `sign` arg should either be 1\n(positive feedback loop) or -1 (negative feedback loop).".into()));
        }
        let mat = self.control_loop_matrix(&args, false)?;
        if bela_matrices::expressions::determinant::det(&mat)? == self.zero() {
            return Err(Error::InvalidArgument(
                "Non-Invertible system inputted.".into(),
            ));
        }
        if self.control_var(&args[0])? != self.control_var(&args[1])? {
            return Err(Error::InvalidArgument(
                "Both `sys1` and `sys2` should be using the same complex variable.".into(),
            ));
        }
        self.control_mimo_feedback_from_validated_args(args)
    }
    fn control_expr_matrix(&self, sys: &Expr) -> Result<Matrix> {
        immutable::to_matrix(&self.control_matrix_of(&self.doit(sys)?)?)
    }
    fn control_checked_mul(&self, a: &Matrix, b: &Matrix) -> Result<Matrix> {
        if a.cols != b.rows {
            return Err(Error::Shape(format!(
                "Matrix size mismatch: ({}, {}) * ({}, {}).",
                a.rows, a.cols, b.rows, b.cols
            )));
        }
        Ok(self.matrix_multiply(a, b, None))
    }
    fn control_mimo_feedback_doit(&self, e: &Expr) -> Result<Expr> {
        self.control_mimo_feedback_eval(e, true, false)
    }
}
