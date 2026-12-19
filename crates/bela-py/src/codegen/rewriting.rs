//! Typed function-class/result codecs for codegen rewriting callbacks.
//! Scalar callbacks use the shared operation table directly.
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use bela_codegen::rewriting::FuncClass;
use bela_codegen::rewriting::{self as rw};
use bela_core::{Expr, Func};

use crate::{Out, ctx, err, require};

/// The `FuncClass` of a function class (`exp`, `cos`, `Pow`).
fn func_class(f: &Bound<'_, PyAny>) -> PyResult<FuncClass> {
    let name: String = f.getattr("__name__")?.extract()?;
    rw::function_class_named(&name).map_err(err)
}

fn func_of(f: &Bound<'_, PyAny>) -> PyResult<Func> {
    let name: String = f.getattr("__name__")?.extract()?;
    rw::function_named(&name).map_err(err)
}

/// `FuncMinusOneOptim._group_Add_terms(add)`.
#[pyfunction]
fn rw_group_add_terms<'py>(
    py: Python<'py>,
    add: &Bound<'py, PyAny>,
    func: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyTuple>> {
    let (n, with, other) =
        rw::group_add_terms(ctx(), &require(add)?, func_class(func)?).map_err(err)?;
    let l = |v: Vec<Expr>| PyList::new(py, v.into_iter().map(Out));
    PyTuple::new(
        py,
        [
            Out(n).into_pyobject(py)?.into_any(),
            l(with)?.into_any(),
            l(other)?.into_any(),
        ],
    )
}

/// `FuncMinusOneOptim`'s cost function.
#[pyfunction]
fn rw_func_m1_cost(e: &Bound<'_, PyAny>, func_m_1: &Bound<'_, PyAny>) -> PyResult<i64> {
    Ok(rw::func_minus_one_cost(
        ctx(),
        &require(e)?,
        func_of(func_m_1)?,
    ))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "rw_exp2_query",
            "rw_exp2_value",
            "rw_log2_cost",
            "rw_logsumexp_query",
            "rw_logsumexp_value",
            "rw_is_log",
            "rw_log1p_value",
        ],
    )?;
    m.add_function(wrap_pyfunction!(rw_group_add_terms, m)?)?;
    m.add_function(wrap_pyfunction!(rw_func_m1_cost, m)?)?;
    Ok(())
}
