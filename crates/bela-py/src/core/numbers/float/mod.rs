//! `Float`'s methods.

use pyo3::exceptions::PyTypeError;
use pyo3::types::{PyDict, PyTuple};
use bela_core::{Expr, Number};

use crate::core::sympify::as_expr;

use super::*;

mod new;

pub(crate) use new::*;

/// `Float(mpf, precision=precision)`, the rebuild of a pickled Float.
#[pyfunction]
pub(crate) fn _float_rebuild<'py>(
    mpf: &Bound<'py, PyAny>,
    precision: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    float_from(mpf, None, Some(precision.clone()))
}

/// `Float.__getnewargs_ex__()`: the mpf with a hexadecimal mantissa, and
/// the precision.
#[pyfunction]
pub(crate) fn float_getnewargs_ex<'py>(f: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = f.py();
    let (sign, man, exp, bc) =
        float_mpf(f).ok_or_else(|| PyTypeError::new_err("expected a Float"))?;
    let args = PyTuple::new(
        py,
        [(sign, format!("{man:x}"), exp, bc)
            .into_pyobject(py)?
            .into_any()],
    )?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("precision", float_prec(f)?)?;
    PyTuple::new(py, [args.into_any(), kwargs.into_any()])
}

pub(crate) fn float_prec(f: &Bound<'_, PyAny>) -> PyResult<i64> {
    match as_expr(f).as_ref().and_then(Expr::as_number) {
        Some(Number::Float(x)) => Ok(x.prec()),
        _ => Err(PyTypeError::new_err("expected a Float")),
    }
}

/// `Float.__reduce__()`.
#[pyfunction]
pub(crate) fn float_reduce<'py>(f: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = f.py();
    let (sign, man, exp, bc) =
        float_mpf(f).ok_or_else(|| PyTypeError::new_err("expected a Float"))?;
    let mpf = (sign, format!("{man:x}"), exp, bc)
        .into_pyobject(py)?
        .into_any();
    let rebuild = py
        .import("sympy_bela._sympy_bela.core.numbers")?
        .getattr("_float_rebuild")?;
    PyTuple::new(
        py,
        [
            rebuild,
            PyTuple::new(py, [mpf, float_prec(f)?.into_pyobject(py)?.into_any()])?.into_any(),
        ],
    )
}

/// `int(f)` of a Float: truncated toward zero.
#[pyfunction]
pub(crate) fn float_int<'py>(f: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = f.py();
    let m = float_mpf(f).ok_or_else(|| PyTypeError::new_err("expected a Float"))?;
    let (p, q) = mpf_ratio(&m)?;
    let v = bela_native::ops::slim_co1_numbers::truncate(p, &q);
    Ok(v.into_pyobject(py)?.into_any())
}

/// `format(f, spec)` of a Float, through its decimal value.
#[pyfunction]
pub(crate) fn float_format<'py>(
    f: &Bound<'py, PyAny>,
    spec: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = f.py();
    let dec = py
        .import("decimal")?
        .getattr("Decimal")?
        .call1((f.str()?,))?;
    py.import("builtins")?.call_method1("format", (dec, spec))
}

/// `Float._new(_mpf_, _prec, zero=True)`: the Float of an mpf tuple,
/// normalized to `_prec` bits (`mpf_norm`); the zero tuple is `S.Zero`
/// (with `zero`) and the special tuples are `nan`, `oo` and `-oo`.
#[pyfunction]
#[pyo3(signature = (_cls, mpf, prec, zero=true))]
pub(crate) fn float_new_mpf<'py>(
    _cls: &Bound<'py, PyAny>,
    mpf: (u8, BigInt, BigInt, i64),
    prec: i64,
    zero: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = _cls.py();
    obj(
        py,
        bela_native::ops::slim_co1_numbers::float_new_mpf(crate::ctx(), mpf, prec, zero)
            .map_err(crate::err)?,
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    new::register(m)?;
    m.add_function(wrap_pyfunction!(float_new_mpf, m)?)?;
    m.add_function(wrap_pyfunction!(_float_rebuild, m)?)?;
    m.add_function(wrap_pyfunction!(float_getnewargs_ex, m)?)?;
    m.add_function(wrap_pyfunction!(float_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(float_int, m)?)?;
    m.add_function(wrap_pyfunction!(float_format, m)?)?;
    Ok(())
}
