//! Binding-only polynomial constructor entry points.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

/// `poly_from_expr(f, *gens, **args)` with `flags` allowed: the poly, or
/// `None` when `f` has no generators (`PolificationFailed`).
#[pyfunction]
#[pyo3(signature = (f, gens, args, flags))]
fn _poly_from_expr_args(
    py: Python<'_>,
    f: &Bound<'_, PyAny>,
    gens: &Bound<'_, PyTuple>,
    args: &Bound<'_, PyDict>,
    flags: Vec<String>,
) -> PyResult<Py<PyAny>> {
    Ok(crate::polys::polyoptions::invoke_kw(
        py,
        &bela_native::ops::slim_po1::slim_po1_polytools::FROM_EXPR_ARGS,
        vec![
            crate::native::convert::retained_value(f),
            crate::native::convert::retained_value(gens.as_any()),
            crate::native::convert::retained_value(args.as_any()),
            bela_native::Value::List(
                flags
                    .into_iter()
                    .map(|s| bela_native::Value::str(&s))
                    .collect(),
            ),
        ],
        vec![],
    )?
    .unbind())
}

/// The pattern of the polynomial functions of `polytools` (`div`,
/// `resultant`, `sturm`, ...): `allowed_flags(args, allowed)`, then
/// `poly_from_expr(f, *gens, **args)` for one expression or
/// `parallel_poly_from_expr(exprs, *gens, **args)`, whose
/// `PolificationFailed` becomes `ComputationFailed(name, len(exprs), exc)`.
/// The polys and `opt.polys`.
#[pyfunction]
fn _polify_args<'py>(
    name: &str,
    exprs: &Bound<'py, PyAny>,
    gens: &Bound<'py, PyTuple>,
    args: &Bound<'py, PyDict>,
    allowed: Vec<String>,
) -> PyResult<Py<PyAny>> {
    Ok(crate::polys::polyoptions::invoke_kw(
        gens.py(),
        &bela_native::ops::slim_po1::slim_po1_polytools::POLIFY_ARGS,
        vec![
            bela_native::Value::str(name),
            crate::native::convert::retained_value(exprs),
            crate::native::convert::retained_value(gens.as_any()),
            crate::native::convert::retained_value(args.as_any()),
            bela_native::Value::List(
                allowed
                    .into_iter()
                    .map(|s| bela_native::Value::str(&s))
                    .collect(),
            ),
        ],
        vec![],
    )?
    .unbind())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_polify_args, m)?)?;
    m.add(
        "_parallel_poly_from_expr",
        crate::native::function(m.as_any(), "_adapter.ar4._parallel_poly_from_expr")?,
    )?;
    crate::native::add_functions(m, &["poly_from_expr"])?;
    m.add_function(wrap_pyfunction!(_poly_from_expr_args, m)?)?;
    Ok(())
}
