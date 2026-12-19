//! `TransferFunction.rewrite(StateSpace)` (the controllable companion
//! realization) and `StateSpace.rewrite(TransferFunction)` (the resolvent
//! `C*(s*I - A)**-1*B + D`), with SymPy's Python arithmetic.
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_matrix::prelude::SolveContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlStateConvertContext {
    /// `tf.rewrite(StateSpace)` of a `TransferFunction`.
    fn control_tf_to_ss(&self, tf: &Expr) -> Result<Expr>;
    /// `ss.rewrite(TransferFunction)`: the rows of transfer functions in
    /// `Symbol('s')` of `(C*(s*eye(n) - A).solve(B) + D).simplify()`.
    fn control_ss_to_tf(&self, ss: &Expr) -> Result<Vec<Vec<Expr>>>;
}

impl ControlStateConvertContext for crate::Context {
    fn control_tf_to_ss(&self, tf: &Expr) -> Result<Expr> {
        if !self.control_tf_properness(tf, super::Properness::Proper)? {
            return Err(Error::InvalidArgument(
                "Transfer Function must be proper.".into(),
            ));
        }
        let (num, den, var) = self.control_tf_parts(tf)?;
        let gens = std::slice::from_ref(var);
        let num = self.poly_new(num, gens, None)?;
        let den = self.poly_new(den, gens, None)?;
        let n = self.poly_degree(&den, 0).unwrap_or(-1);
        let Some(nd) = self.poly_degree(&num, 0) else {
            return Err(Error::Type(
                "can't multiply sequence by non-int of type 'Infinity'".into(),
            ));
        };
        // `[0]*(n - deg(num)) + num.all_coeffs()`.
        let mut nc = vec![self.zero(); (n - nd).max(0) as usize];
        nc.extend(self.poly_all_coeffs(&num)?);
        let dc = self.poly_all_coeffs(&den)?;
        if n < 1 {
            return Err(Error::InvalidArgument(format!(
                "Cannot create a {} x 1 matrix. Both dimensions must be positive",
                n - 1
            )));
        }
        let n = n as usize;
        let mut a = Matrix::zeros(self, n, n);
        for i in 0..n - 1 {
            a.data[i * n + i + 1] = self.one();
        }
        for i in 0..n {
            a.data[(n - 1) * n + i] = self.py_div(&self.py_neg(&dc[n - i])?, &dc[0])?;
        }
        let mut b = Matrix::zeros(self, n, 1);
        b.data[n - 1] = self.one();
        let c = (1..=n)
            .rev()
            .map(|i| self.py_sub(&nc[i], &self.py_mul(&dc[i], &nc[0])?))
            .collect::<Result<Vec<_>>>()?;
        self.control_state_pack(vec![
            a,
            b,
            Matrix::new(1, n, c),
            Matrix::new(1, 1, vec![nc[0].clone()]),
        ])
    }
    fn control_ss_to_tf(&self, ss: &Expr) -> Result<Vec<Vec<Expr>>> {
        let [a, b, c, d] = self.control_ss_matrices(ss)?;
        let s = self.symbol("s");
        let si = self.matrix_scalar_mul(&Matrix::eye(self, a.rows), &s, true);
        // `sI - A` is `sI + (-A)`, the immutable `-A` first.
        let resolvent = self.matrix_add(&self.matrix_neg(&a), &si);
        let x = self.matrix_solve_gj(&resolvent, &b)?;
        let g = self.matrix_add(&self.matrix_multiply(&c, &x, None), &d);
        let g = self.control_applyfunc(&g, |e| {
            self.simplify(e, crate::build::simplify_settings::SimplifyOpts::default())
        })?;
        (0..g.rows)
            .map(|i| {
                (0..g.cols)
                    .map(|j| self.control_tf_from_rational(g.get(i, j), &s))
                    .collect()
            })
            .collect()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlStateConvertContextInternal {
    /// A system as a `StateSpace`: `sys.doit()`, realized when it is a
    /// `TransferFunction` (a `TransferFunctionMatrix` is refused as
    /// SymPy's rewrite refuses it).
    fn control_realize(&self, e: &Expr) -> Result<Expr>;
}

impl ControlStateConvertContextInternal for crate::Context {
    fn control_realize(&self, e: &Expr) -> Result<Expr> {
        let e = self.doit(e)?;
        match e.node() {
            crate::Node::Compound(crate::control::head::TRANSFER_FUNCTION, _) => {
                self.control_tf_to_ss(&e)
            }
            crate::Node::Compound(crate::control::head::TRANSFER_FUNCTION_MATRIX, a) => {
                // `Basic.rewrite` realizes each entry in order, then the
                // `TransferFunctionMatrix` of `StateSpace` entries refuses
                // them.
                for row in a[0].args() {
                    for x in row.args() {
                        if matches!(
                            x.node(),
                            crate::Node::Compound(crate::control::head::TRANSFER_FUNCTION, _)
                        ) {
                            self.control_tf_to_ss(x)?;
                        }
                    }
                }
                Err(Error::Attribute(
                    "'StateSpace' object has no attribute 'var'".into(),
                ))
            }
            _ => Ok(e),
        }
    }
}
