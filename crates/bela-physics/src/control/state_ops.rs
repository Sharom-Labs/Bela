//! `StateSpace` arithmetic (`-ss`, `ss + ss`, `ss * ss`, scalar `+`/`*`)
//! and `append`, with SymPy's block ordering and errors.
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Node, Result};

/// A scalar operand of `StateSpace.__add__`, `__mul__` or `__rmul__`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateScalarOp {
    /// `ss + k` (or `k + ss`): `k` added to every entry of `D`.
    Add,
    /// `ss * k`: `C` and `D` scaled.
    Mul,
    /// `k * ss`: `B` and `D` scaled.
    RMul,
}

pub(crate) fn is_state(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(crate::control::head::STATE_SPACE, _)
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlStateOpsContext {
    /// `A`, `B`, `C` and `D` of a `StateSpace`.
    fn control_ss_matrices(&self, e: &Expr) -> Result<[Matrix; 4]>;
    /// `-ss`: `StateSpace(A, B, -C, -D)`.
    fn control_ss_neg(&self, e: &Expr) -> Result<Expr>;
    /// `ss + k`, `ss * k` or `k * ss` of a scalar `k` (SymPy's Python
    /// `int`, `float`, `complex` or a `Symbol`, sympified).
    fn control_ss_scalar(&self, e: &Expr, k: &Expr, op: StateScalarOp) -> Result<Expr>;
    /// `ss + b`, `ss * b` or `b * ss` of a Python `bool` `b`: Python adds
    /// it to an `Integer` entry as `int`, and any other entry refuses it.
    fn control_ss_scalar_bool(&self, e: &Expr, b: bool, op: StateScalarOp) -> Result<Expr>;
    /// `ss1 + ss2`: the parallel connection.
    fn control_ss_add(&self, left: &Expr, right: &Expr) -> Result<Expr>;
    /// `ss1 * ss2`: the series connection, `ss2` first.
    fn control_ss_mul(&self, left: &Expr, right: &Expr) -> Result<Expr>;
    /// `ss1.append(ss2)`: the block-diagonal union of two systems.
    fn control_ss_append(&self, left: &Expr, right: &Expr) -> Result<Expr>;
}

impl ControlStateOpsContext for crate::Context {
    fn control_ss_matrices(&self, e: &Expr) -> Result<[Matrix; 4]> {
        if !is_state(e) {
            return Err(Error::Type(format!(
                "expected a StateSpace, got {}",
                crate::order::class_name(e)
            )));
        }
        let a = e.args();
        Ok([
            bela_core::matrix_node::to_matrix(&a[0])?,
            bela_core::matrix_node::to_matrix(&a[1])?,
            bela_core::matrix_node::to_matrix(&a[2])?,
            bela_core::matrix_node::to_matrix(&a[3])?,
        ])
    }
    fn control_ss_neg(&self, e: &Expr) -> Result<Expr> {
        let [a, b, c, d] = self.control_ss_matrices(e)?;
        self.control_state_pack(vec![a, b, self.matrix_neg(&c), self.matrix_neg(&d)])
    }
    fn control_ss_scalar(&self, e: &Expr, k: &Expr, op: StateScalarOp) -> Result<Expr> {
        let [a, b, c, d] = self.control_ss_matrices(e)?;
        let add = |m: &Matrix| self.control_applyfunc(m, |x| self.py_add(x, k));
        let mul = |m: &Matrix| self.control_applyfunc(m, |x| self.py_mul(x, k));
        let mats = match op {
            StateScalarOp::Add => vec![a, b, c, add(&d)?],
            StateScalarOp::RMul => vec![a, mul(&b)?, c, mul(&d)?],
            StateScalarOp::Mul => vec![a, b, mul(&c)?, mul(&d)?],
        };
        self.control_state_pack(mats)
    }
    fn control_ss_scalar_bool(&self, e: &Expr, b: bool, op: StateScalarOp) -> Result<Expr> {
        let k = self.integer(i64::from(b));
        let f = |x: &Expr, sym: &str| {
            if matches!(x.node(), Node::Number(crate::Number::Integer(_))) {
                Ok(if sym == "+" {
                    self.py_add(x, &k)?
                } else {
                    self.py_mul(x, &k)?
                })
            } else {
                Err(Error::Type(format!(
                    "unsupported operand type(s) for {sym}: '{}' and 'bool'",
                    crate::order::class_name(x)
                )))
            }
        };
        let [a, b, c, d] = self.control_ss_matrices(e)?;
        let add = |m: &Matrix| self.control_applyfunc(m, |x| f(x, "+"));
        let mul = |m: &Matrix| self.control_applyfunc(m, |x| f(x, "*"));
        let mats = match op {
            StateScalarOp::Add => vec![a, b, c, add(&d)?],
            StateScalarOp::RMul => vec![a, mul(&b)?, c, mul(&d)?],
            StateScalarOp::Mul => vec![a, b, mul(&c)?, mul(&d)?],
        };
        self.control_state_pack(mats)
    }
    fn control_ss_add(&self, left: &Expr, right: &Expr) -> Result<Expr> {
        if !is_state(right) {
            return Err(Error::InvalidArgument(
                "Addition is only supported for 2 State Space models.".into(),
            ));
        }
        let l = self.control_signal_counts(left)?;
        if l != self.control_signal_counts(right)? {
            return Err(Error::Shape(
                "Systems with incompatible inputs and outputs cannot be added.".into(),
            ));
        }
        self.control_state_binary(left, right, false)
    }
    fn control_ss_mul(&self, left: &Expr, right: &Expr) -> Result<Expr> {
        if !is_state(right) {
            return Err(Error::InvalidArgument(
                "Multiplication is only supported for 2 State Space models.".into(),
            ));
        }
        if self.control_signal_counts(left)?.0 != self.control_signal_counts(right)?.1 {
            return Err(Error::Shape(
                "Systems with incompatible inputs and outputs cannot be multiplied.".into(),
            ));
        }
        self.control_state_binary(left, right, true)
    }
    fn control_ss_append(&self, left: &Expr, right: &Expr) -> Result<Expr> {
        let x = self.control_ss_matrices(left)?;
        let y = self.control_ss_matrices(right)?;
        // (states, inputs, outputs) of each.
        let p = [x[0].rows, x[3].cols, x[3].rows];
        let q = [y[0].rows, y[3].cols, y[3].rows];
        let mut mats = Vec::new();
        for (i, (r, c)) in [(0, 0), (0, 1), (2, 0), (2, 1)].into_iter().enumerate() {
            let mut m = Matrix::zeros(self, p[r] + q[r], p[c] + q[c]);
            for (src, (r0, c0)) in [(&x[i], (0, 0)), (&y[i], (p[r], p[c]))] {
                for a in 0..src.rows {
                    for b in 0..src.cols {
                        m.data[(r0 + a) * m.cols + c0 + b] = src.get(a, b).clone();
                    }
                }
            }
            mats.push(m);
        }
        self.control_state_pack(mats)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlStateOpsContextInternal {
    /// `M.applyfunc(f)`: `f` of each stored entry, and `f(0)` of the
    /// others unless that is the integer zero.
    fn control_applyfunc(&self, m: &Matrix, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Matrix>;
}

impl ControlStateOpsContextInternal for crate::Context {
    fn control_applyfunc(&self, m: &Matrix, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Matrix> {
        let zero = self.zero();
        let mut fzero = None;
        let mut data = Vec::with_capacity(m.data.len());
        for x in &m.data {
            if crate::matrix_data::falsy(x) {
                if fzero.is_none() {
                    fzero = Some(f(&zero)?);
                }
                let v = fzero.clone().unwrap();
                data.push(if crate::matrix_data::stored(&v) {
                    v
                } else {
                    zero.clone()
                });
            } else {
                data.push(f(x)?);
            }
        }
        Ok(Matrix::new(m.rows, m.cols, data))
    }
}
