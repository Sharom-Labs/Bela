//! parameters adapter support.

use crate::*;

/// SymPy's `global_parameters.evaluate` (per thread, in the engine, where
/// the C API and the shared kernels read it too).
pub(crate) fn evaluating() -> bool {
    bela_core::parameters::evaluate()
}

#[pyfunction]
pub(crate) fn _get_evaluate() -> bool {
    evaluating()
}

#[pyfunction]
pub(crate) fn _set_evaluate(on: bool) {
    // global_parameters.__setattr__ clears cacheit entries before changing
    // a parameter (the engine clears its memos on a change).
    bela_core::parameters::set_evaluate(on);
}

/// `global_parameters.exp_is_pow` (per thread, in the engine).
#[pyfunction]
pub(crate) fn _get_exp_is_pow() -> bool {
    bela_core::parameters::exp_is_pow()
}

#[pyfunction]
pub(crate) fn _set_exp_is_pow(on: bool) {
    bela_core::parameters::set_exp_is_pow(on);
}

/// `global_parameters.distribute` (per thread, in the engine).
#[pyfunction]
pub(crate) fn _get_distribute() -> bool {
    bela_core::parameters::distribute()
}

#[pyfunction]
pub(crate) fn _set_distribute(on: bool) {
    bela_core::parameters::set_distribute(on);
}
