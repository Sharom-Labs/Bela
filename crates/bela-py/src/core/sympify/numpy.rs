//! NumPy scalars and arrays.

use pyo3::types::{PyComplex, PyType};

use crate::core::numbers::float_from;
use crate::{Out, ctx, err, integer_from_py};

use super::*;

/// Whether `a` is a NumPy object (without importing NumPy).
#[pyfunction]
#[pyo3(name = "_is_numpy_instance")]
pub(crate) fn is_numpy_instance(a: &Bound<'_, PyAny>) -> PyResult<bool> {
    for t in a.get_type().mro().iter() {
        if type_module(t.cast::<PyType>()?)? == "numpy" {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A NumPy scalar: its Python value, or for floating types a Float of the
/// type's precision.
pub(crate) fn convert_numpy_types<'py>(
    a: &Bound<'py, PyAny>,
    opts: &Options<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = a.py();
    let np = py.import("numpy")?;
    if !a.is_instance(&np.getattr("floating")?)? {
        if np.call_method1("iscomplex", (a,))?.is_truthy()? {
            let complex = py.get_type::<PyComplex>();
            let conv = sympy_converter(py)
                .get_item(&complex)?
                .expect("a complex converter");
            return conv.call1((a.call_method0("item")?,));
        }
        return convert_with(&a.call_method0("item")?, opts);
    }
    let prec: i64 = np
        .call_method1("finfo", (a,))?
        .getattr("nmant")?
        .extract::<i64>()?
        + 1;
    if np.call_method1("isposinf", (a,))?.is_truthy()? {
        return special(py, "oo");
    }
    if np.call_method1("isneginf", (a,))?.is_truthy()? {
        return special(py, "-oo");
    }
    let (p, q): (num_bigint::BigInt, num_bigint::BigInt) =
        a.call_method0("as_integer_ratio")?.extract()?;
    let r = Out(ctx()
        .rational(integer_from_py(p), integer_from_py(q))
        .map_err(err)?)
    .into_pyobject(py)?;
    float_from(&r, None, Some(prec.into_pyobject(py)?.into_any()))
}
