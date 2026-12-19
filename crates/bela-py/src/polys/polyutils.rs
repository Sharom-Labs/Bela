//! Binding-only polynomial utility entry points.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
/// `_sort_gens(gens, **args)`.
#[pyfunction]
#[pyo3(signature = (gens, **args))]
fn _sort_gens<'py>(
    gens: &Bound<'py, PyAny>,
    args: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyTuple>> {
    Ok(crate::polys::polyoptions::invoke_kw(
        gens.py(),
        &bela_native::ops::slim_po1::slim_po1_polyutils::SORT_GENS,
        vec![crate::native::convert::retained_value(gens)],
        args.map(|d| {
            d.iter()
                .map(|(k, v)| {
                    Ok((
                        k.extract::<String>()?,
                        crate::native::convert::retained_value(&v),
                    ))
                })
                .collect::<PyResult<Vec<_>>>()
        })
        .transpose()?
        .unwrap_or_default(),
    )?
    .cast_into::<PyTuple>()?)
}

/// `_analyze_gens(gens)`.
#[pyfunction]
fn _analyze_gens<'py>(gens: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    Ok(crate::polys::polyoptions::invoke_kw(
        gens.py(),
        &bela_native::ops::slim_po1::slim_po1_polyutils::ANALYZE_GENS,
        vec![crate::native::convert::retained_value(gens)],
        vec![],
    )?
    .cast_into::<PyTuple>()?)
}

/// `_sort_factors(factors, multiple=True)`: by length, then multiplicity
/// (with `multiple`), then the factor itself.
#[pyfunction]
#[pyo3(signature = (factors, **args))]
fn _sort_factors<'py>(
    factors: &Bound<'py, PyAny>,
    args: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyList>> {
    Ok(crate::polys::polyoptions::invoke_kw(
        factors.py(),
        &bela_native::ops::slim_po1::slim_po1_polyutils::SORT_FACTORS,
        vec![crate::native::convert::retained_value(factors)],
        args.map(|d| {
            d.iter()
                .map(|(k, v)| {
                    Ok((
                        k.extract::<String>()?,
                        crate::native::convert::retained_value(&v),
                    ))
                })
                .collect::<PyResult<Vec<_>>>()
        })
        .transpose()?
        .unwrap_or_default(),
    )?
    .cast_into::<PyList>()?)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_sort_gens, m)?)?;
    m.add(
        "_unify_gens",
        crate::native::function(m.as_any(), "_adapter.ar4._unify_gens")?,
    )?;
    m.add_function(wrap_pyfunction!(_analyze_gens, m)?)?;
    m.add_function(wrap_pyfunction!(_sort_factors, m)?)?;
    Ok(())
}
