//! Binding-only legacy signatures; all dense algorithms use the shared table.
use pyo3::prelude::*;
use pyo3::types::PyTuple;
type Obj<'py> = Bound<'py, PyAny>;

// Retain the existing generated PyO3 signature/coercion for swaps. This shim
// performs no inference, arithmetic, iteration, or publication itself.
#[doc = bela_docs::sympy__polys__matrices__dense__ddm_ilu_solve!()]
#[allow(non_snake_case)]
#[pyfunction]
pub fn ddm_ilu_solve(
    x: &Obj<'_>,
    L: &Obj<'_>,
    U: &Obj<'_>,
    swaps: Vec<(usize, usize)>,
    b: &Obj<'_>,
) -> PyResult<()> {
    let py = x.py();
    let swaps = swaps.into_pyobject(py)?.into_any();
    crate::native::call(
        py,
        "ddm_ilu_solve",
        &PyTuple::new(py, [x, L, U, &swaps, b])?,
        None,
    )?;
    Ok(())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["ddm_imatmul"])?;
    m.add_function(wrap_pyfunction!(ddm_ilu_solve, m)?)?;
    crate::native::add_functions(
        m,
        &[
            "ddm_irref",
            "ddm_ilu",
            "ddm_berk",
            "ddm_idet",
            "ddm_iinv",
            "ddm_ilu_split",
            "ddm_irref_den",
            "ddm_transpose",
            "ddm_iadd",
            "ddm_isub",
            "ddm_ineg",
            "ddm_imul",
            "ddm_irmul",
        ],
    )
}
