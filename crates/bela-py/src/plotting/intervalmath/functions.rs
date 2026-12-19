//! The `lib_interval` functions over `bela_plotting::intervalmath::
//! functions`: arguments converted to numbers or intervals, and what each
//! function answers for other types.
use pyo3::exceptions::{PyNotImplementedError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_plotting::intervalmath::float::{py_max, py_min};
use bela_plotting::intervalmath::functions::{self as f, Arg};
use bela_plotting::intervalmath::{self as im};

use super::interval::{Interval, is_num, num, zerodiv};

/// A number, an interval, or `None` for anything else.
fn arg(x: &Bound<'_, PyAny>) -> PyResult<Option<Arg>> {
    if is_num(x) {
        Ok(Some(Arg::Num(num(x)?)))
    } else if let Ok(i) = x.cast::<Interval>() {
        Ok(Some(Arg::Iv(i.borrow().0.clone())))
    } else {
        Ok(None)
    }
}

/// How a function answers an argument of another type: raise
/// `NotImplementedError`, return the class itself, or return `None`.
#[derive(Clone, Copy)]
enum Otherwise {
    Raise,
    ReturnClass,
}

fn out(py: Python<'_>, r: Option<im::Interval>, otherwise: Otherwise) -> PyResult<Py<PyAny>> {
    match r {
        Some(i) => Ok(Py::new(py, Interval(i))?.into_any()),
        None => match otherwise {
            Otherwise::Raise => Err(PyNotImplementedError::new_err(())),
            Otherwise::ReturnClass => {
                Ok(py.get_type::<PyNotImplementedError>().into_any().unbind())
            }
        },
    }
}

/// `f` of a number or an interval argument.
fn apply(
    x: &Bound<'_, PyAny>,
    otherwise: Otherwise,
    f: impl FnOnce(&Arg) -> PyResult<im::Interval>,
) -> PyResult<Py<PyAny>> {
    let r = arg(x)?.map(|a| f(&a)).transpose()?;
    out(x.py(), r, otherwise)
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__sin!()]
fn sin(x: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    apply(x, Otherwise::Raise, |a| f::sin(a).map_err(zerodiv))
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__cos!()]
fn cos(x: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    apply(x, Otherwise::Raise, |a| f::cos(a).map_err(zerodiv))
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__tan!()]
#[pyfunction]
fn tan<'py>(x: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let s = sin(x)?.into_bound(x.py());
    let c = cos(x)?.into_bound(x.py());
    s.div(c)
}

fn extremum(args: &Bound<'_, PyTuple>, pick: fn(&[f64]) -> f64) -> PyResult<Py<PyAny>> {
    let py = args.py();
    let mut parsed = Vec::new();
    for a in args.iter() {
        match arg(&a)? {
            None => return Ok(py.get_type::<PyNotImplementedError>().into_any().unbind()),
            Some(v) => parsed.push(v),
        }
    }
    out(py, Some(f::extremum(&parsed, pick)), Otherwise::Raise)
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__imin!()]
#[pyfunction(signature = (*args))]
fn imin(args: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
    extremum(args, py_min)
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__imax!()]
#[pyfunction(signature = (*args))]
fn imax(args: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
    extremum(args, py_max)
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__tanh!()]
#[pyfunction]
fn tanh(x: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    // NumPy's float64 tanh is its own vectorized kernel, not the C
    // library's: evaluate through it so endpoints agree bit for bit.
    let py = x.py();
    let np_tanh = py.import("numpy")?.getattr("tanh")?;
    let r = arg(x)?
        .map(|a| -> PyResult<im::Interval> {
            let mut err = None;
            let i = f::monotone(&a, |v| {
                match np_tanh.call1((v,)).and_then(|t| t.extract()) {
                    Ok(t) => t,
                    Err(e) => {
                        err.get_or_insert(e);
                        f64::NAN
                    }
                }
            });
            err.map_or(Ok(i), Err)
        })
        .transpose()?;
    out(py, r, Otherwise::Raise)
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__asinh!()]
#[pyfunction]
fn asinh(x: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    apply(x, Otherwise::ReturnClass, |a| Ok(f::asinh(a)))
}

/// Fold three-valued (truth, validity) pairs: `and_` picks the dominant
/// truth value for And (`False`) or Or (`True`).
fn fold<'py>(args: &Bound<'py, PyTuple>, dominant: bool) -> PyResult<Bound<'py, PyAny>> {
    let py = args.py();
    let mut it = args.iter();
    let Some(mut acc) = it.next() else {
        return Err(PyTypeError::new_err(
            "reduce() of empty iterable with no initial value",
        ));
    };
    let is = |v: &Bound<'_, PyAny>, b: bool| v.is(pyo3::types::PyBool::new(py, b).as_any());
    for b in it {
        let mut pair = Vec::with_capacity(2);
        for k in 0..2 {
            let (x, y) = (acc.get_item(k)?, b.get_item(k)?);
            pair.push(if is(&x, dominant) || is(&y, dominant) {
                Some(dominant)
            } else if x.is_none() || y.is_none() {
                None
            } else {
                Some(!dominant)
            });
        }
        acc = PyTuple::new(
            py,
            pair.into_iter().map(|v| super::membership::to_py(py, v)),
        )?
        .into_any();
    }
    Ok(acc)
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__And!()]
#[pyfunction(name = "And", signature = (*args))]
fn and_<'py>(args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
    fold(args, false)
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__plotting__intervalmath__lib_interval__Or!()]
#[pyfunction(name = "Or", signature = (*args))]
fn or_<'py>(args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
    fold(args, true)
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(tan, m)?)?;
    m.add_function(wrap_pyfunction!(imin, m)?)?;
    m.add_function(wrap_pyfunction!(imax, m)?)?;
    m.add_function(wrap_pyfunction!(tanh, m)?)?;
    m.add_function(wrap_pyfunction!(asinh, m)?)?;
    m.add_function(wrap_pyfunction!(and_, m)?)?;
    m.add_function(wrap_pyfunction!(or_, m)?)?;
    for name in [
        "Abs", "acos", "asin", "atan", "ceil", "exp", "floor", "log", "log10", "sinh", "sin",
        "cos", "sqrt", "acosh", "atanh", "cosh",
    ] {
        m.add(
            name,
            crate::native::function(m.as_any(), &format!("intervalmath.{name}"))?,
        )?;
    }
    Ok(())
}
