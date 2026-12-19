//! Dense algorithms imported lazily by kernel consumers (series and polys).
//! The data and elementary arithmetic are kernel-owned; elimination is not.

use std::sync::OnceLock;

use crate::matrix_data::{DetMethod, MResult, Matrix, MatrixError, ZeroTest};
use crate::{Context, Expr};

pub type Lu = (Matrix, Vec<(usize, usize)>);
pub type Rref = (Matrix, Vec<usize>);

pub trait MatrixAlgorithms: Send + Sync + 'static {
    fn det(&self, _cx: &Context, _m: &Matrix, _method: DetMethod) -> MResult<Expr> {
        Err(uninstalled())
    }
    fn det_with_zero(
        &self,
        _cx: &Context,
        _m: &Matrix,
        _method: DetMethod,
        _zero: ZeroTest,
    ) -> MResult<Expr> {
        Err(uninstalled())
    }
    fn lu_solve(&self, _cx: &Context, _m: &Matrix, _rhs: &Matrix) -> MResult<Matrix> {
        Err(uninstalled())
    }
    fn lu_decomposition(&self, _cx: &Context, _m: &Matrix, _rankcheck: bool) -> MResult<Lu> {
        Err(uninstalled())
    }
    fn rref(&self, _cx: &Context, _m: &Matrix, _last: bool, _zero: ZeroTest) -> MResult<Rref> {
        Err(uninstalled())
    }
    fn exp(&self, _cx: &Context, _m: &Matrix) -> MResult<Matrix> {
        Err(uninstalled())
    }
}

fn uninstalled() -> MatrixError {
    crate::ext::required::missing("bela-matrix", "dense matrix algorithms").into()
}

static ALGORITHMS: OnceLock<&'static dyn MatrixAlgorithms> = OnceLock::new();
struct Uninstalled;
impl MatrixAlgorithms for Uninstalled {}

pub fn register(algorithms: &'static dyn MatrixAlgorithms) {
    let _ = ALGORITHMS.set(algorithms);
}

pub fn algorithms() -> &'static dyn MatrixAlgorithms {
    ALGORITHMS.get().copied().unwrap_or(&Uninstalled)
}
