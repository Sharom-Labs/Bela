//! The conversions of `_sympy_converter`: Python's numbers and containers, and
//! mpmath's, gmpy2's and python-flint's numbers (registered when first seen).

use std::collections::HashSet;
use std::sync::Mutex;

use pyo3::exceptions::PyTypeError;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyComplex, PyInt, PyTuple, PyType};
use bela_core::Special;

use crate::core::core_attr;
use crate::core::numbers::{float_from, float_tuple};
use crate::{Out, convert, ctx, err, integer_from_py};

use super::*;

/// The packages whose number types have had their converters registered.
pub(crate) static LAZY_REGISTERED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// An int or a float as an expression.
pub(crate) fn number<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let e = convert(a)?.expect("an int or a float");
    Out(e).into_pyobject(a.py())
}

/// Convert an int or a float.
#[pyfunction]
pub(crate) fn _sympify_number<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    crate::sympify(a)?.into_pyobject(a.py())
}

/// A complex number as `re + im*I`; a NumPy complex's parts are NumPy
/// floats, of its precision.
#[pyfunction]
pub(crate) fn _sympify_complex<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = a.py();
    let i = Out(ctx().special(Special::ImaginaryUnit)).into_pyobject(py)?;
    let (re, im) = if a.is_exact_instance_of::<PyComplex>() {
        (number(&a.getattr("real")?)?, number(&a.getattr("imag")?)?)
    } else {
        (
            sympify_value(&a.getattr("real")?)?,
            sympify_value(&a.getattr("imag")?)?,
        )
    };
    re.add(im.mul(i)?)
}

#[pyfunction]
pub(crate) fn _sympify_bool<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let name = if a.is_truthy()? { "True" } else { "False" };
    special(a.py(), name)
}

pub(crate) fn special<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    crate::special(py, name)
}

/// A `fractions.Fraction`, gmpy2 `mpq` or the like (`numerator`,
/// `denominator`) as a Rational.
#[pyfunction]
pub(crate) fn _sympify_fraction<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    rational(a, "numerator", "denominator")
}

/// A python-flint `fmpq` (`p`, `q`) as a Rational.
#[pyfunction]
pub(crate) fn _sympify_fmpq<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    rational(a, "p", "q")
}

pub(crate) fn rational<'py>(
    a: &Bound<'py, PyAny>,
    p: &str,
    q: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let py = a.py();
    let int = py.get_type::<PyInt>();
    let p = integer_from_py(int.call1((a.getattr(p)?,))?.extract()?);
    let q = integer_from_py(int.call1((a.getattr(q)?,))?.extract()?);
    Out(ctx().rational(p, q).map_err(err)?).into_pyobject(py)
}

/// An integer type of gmpy2 or python-flint, by `int(a)`.
#[pyfunction]
pub(crate) fn _sympify_int_like<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = a.py();
    let v = py.get_type::<PyInt>().call1((a,))?.extract()?;
    Out(ctx().integer(integer_from_py(v))).into_pyobject(py)
}

/// A `decimal.Decimal`, as `Float(a)`.
#[pyfunction]
pub(crate) fn _sympify_decimal<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    float_from(a, None, None)
}

/// A `tuple`, as `Tuple(*a)`.
#[pyfunction]
pub(crate) fn _sympify_tuple<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    static TUPLE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let py = a.py();
    core_attr(py, &TUPLE, "containers", "Tuple")?.call1(a.cast::<PyTuple>()?)
}

/// A `dict`, as `Dict(*a.items())`.
#[pyfunction]
pub(crate) fn _sympify_dict<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let items = PyTuple::new(
        a.py(),
        a.call_method0("items")?
            .try_iter()?
            .collect::<PyResult<Vec<_>>>()?,
    )?;
    missing(a.py(), "Dict")?.call1(items)
}

/// A `set` or `frozenset`, as `FiniteSet(*a)`.
#[pyfunction]
pub(crate) fn _sympify_set<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let items = PyTuple::new(a.py(), a.try_iter()?.collect::<PyResult<Vec<_>>>()?)?;
    missing(a.py(), "FiniteSet")?.call1(items)
}

/// A `range`, as `Range(start, stop, step)`.
#[pyfunction]
pub(crate) fn _sympify_range<'py>(a: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let args = (a.getattr("start")?, a.getattr("stop")?, a.getattr("step")?);
    missing(a.py(), "Range")?.call1(args)
}

/// An mpmath `mpf` or `mpc`, of its context's precision.
#[pyfunction]
pub(crate) fn _sympify_mpmath<'py>(x: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let prec = x.getattr("context")?.getattr("prec")?.extract()?;
    _from_mpmath(x, prec)
}

/// An mpmath `mpf` or `mpc` as a Float (sum) of precision `prec`.
#[pyfunction]
pub(crate) fn _from_mpmath<'py>(x: &Bound<'py, PyAny>, prec: i64) -> PyResult<Bound<'py, PyAny>> {
    let py = x.py();
    if let Some(mpf) = x.get_attr_opt("_mpf_")? {
        return float_tuple(&mpf, prec, true);
    }
    if let Some(mpc) = x.get_attr_opt("_mpc_")? {
        let (re, im): (Bound<'py, PyAny>, Bound<'py, PyAny>) = mpc.extract()?;
        let i = Out(ctx().special(Special::ImaginaryUnit)).into_pyobject(py)?;
        let im = float_tuple(&im, prec, true)?.mul(i)?;
        return float_tuple(&re, prec, true)?.add(im);
    }
    Err(PyTypeError::new_err("expected mpf or mpc"))
}

/// Register the converters of the number types of `cls`'s package
/// (mpmath, gmpy2 or python-flint), which is imported already since one of
/// its objects exists. True if any were added.
pub(crate) fn register_lazy_converters(cls: &Bound<'_, PyType>) -> PyResult<bool> {
    let py = cls.py();
    let module = type_module(cls)?;
    let root = module.split('.').next().unwrap_or_default();
    if !matches!(root, "mpmath" | "gmpy2" | "flint") {
        return Ok(false);
    }
    {
        let mut done = LAZY_REGISTERED.lock().unwrap();
        if !done
            .get_or_insert_with(HashSet::new)
            .insert(root.to_string())
        {
            return Ok(false);
        }
    }
    let ours = sympy_converter(py);
    let m = py.import("sympy_bela._sympy_bela.core.sympify")?;
    match root {
        "mpmath" => {
            let mpmath = py.import("mpmath")?;
            let mpnumeric = mpmath.getattr("ctx_mp_python")?.getattr("mpnumeric")?;
            ours.set_item(mpnumeric, m.getattr("_sympify_mpmath")?)?;
            py.import("sympy_bela.matrices.immutable")?
                .call_method0("_register_mpmath_matrix")?;
        }
        "gmpy2" => {
            let gmpy2 = py.import("gmpy2")?;
            let mpz = gmpy2.call_method1("mpz", (1,))?.get_type();
            let mpq = gmpy2.call_method1("mpq", (1, 2))?.get_type();
            ours.set_item(mpz, m.getattr("_sympify_int_like")?)?;
            ours.set_item(mpq, m.getattr("_sympify_fraction")?)?;
        }
        _ => {
            let flint = py.import("flint")?;
            ours.set_item(flint.getattr("fmpz")?, m.getattr("_sympify_int_like")?)?;
            ours.set_item(flint.getattr("fmpq")?, m.getattr("_sympify_fmpq")?)?;
        }
    }
    Ok(true)
}
