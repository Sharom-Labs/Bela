//! Install the dense algorithms used through the kernel's lazy imports.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::matrix_algorithms::{Lu, MatrixAlgorithms, Rref};
use crate::{Context, Expr};

use super::{DetMethod, MResult, Matrix, NativeElimination, ZeroTest};

struct Algorithms;
impl MatrixAlgorithms for Algorithms {
    fn det(&self, cx: &Context, m: &Matrix, method: DetMethod) -> MResult<Expr> {
        cx.matrix_det(m, method)
    }
    fn det_with_zero(
        &self,
        cx: &Context,
        m: &Matrix,
        method: DetMethod,
        zero: ZeroTest,
    ) -> MResult<Expr> {
        cx.matrix_det_with(m, method, &mut NativeElimination { context: cx, zero })
    }
    fn lu_solve(&self, cx: &Context, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        cx.matrix_lu_solve(m, rhs)
    }
    fn lu_decomposition(&self, cx: &Context, m: &Matrix, rankcheck: bool) -> MResult<Lu> {
        cx.lu_decomposition_simple(m, rankcheck)
    }
    fn rref(&self, cx: &Context, m: &Matrix, last: bool, zero: ZeroTest) -> MResult<Rref> {
        cx.matrix_rref_with(m, last, &mut NativeElimination { context: cx, zero })
    }
    fn exp(&self, cx: &Context, m: &Matrix) -> MResult<Matrix> {
        cx.matrix_exp(m)
    }
}

pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| crate::matrix_algorithms::register(&Algorithms));
}
