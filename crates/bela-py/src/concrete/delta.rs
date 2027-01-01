//! `sympy.concrete.delta`: sums and products containing `KroneckerDelta`
//! (in Rust, `bela_core`'s `deltaproduct` and `deltasummation`).
#[allow(unused_imports)]
use bela_concrete::prelude::*;

use pyo3::prelude::*;

use crate::{Out, ctx, err};

fn expr(x: &Bound<'_, PyAny>) -> PyResult<bela_core::Expr> {
    crate::core::sympify::sympify_expr(x)
}

// `deltaproduct(f, limit)`.
// Python docstring: SymPy's (see crate::sympy_docs).
// `deltasummation(f, limit, no_piecewise=False)`.
// Python docstring: SymPy's (see crate::sympy_docs).

/// `_extract_delta(expr, index)`: `(delta or None, rest)`.
#[pyfunction]
fn _extract_delta(e: &Bound<'_, PyAny>, index: &Bound<'_, PyAny>) -> PyResult<(Option<Out>, Out)> {
    let (e, index) = (expr(e)?, expr(index)?);
    let (d, rest) = ctx().extract_delta(&e, &index).map_err(err)?;
    Ok((d.map(Out), Out(rest)))
}

/// `_simplify_delta(expr)`: normalize the equality of the delta's indices.
#[pyfunction]
#[pyo3(signature = (expr))]
fn _simplify_delta(expr: &Bound<'_, PyAny>) -> PyResult<Out> {
    let e = crate::core::sympify::sympify_expr(expr)?;
    bela_concrete::delta::simplify_delta(&ctx(), &e)
        .map(Out)
        .map_err(err)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_extract_delta, m)?)?;
    m.add_function(wrap_pyfunction!(_simplify_delta, m)?)?;
    Ok(())
}
