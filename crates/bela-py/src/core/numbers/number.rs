//! `Number`'s constructor and methods, and the constants'.

use num_bigint::BigInt;
use num_traits::One;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::types::{PyFloat, PyInt, PyString, PyTuple};
use bela_core::{Node, Special};

use crate::core::sympify::sympify_value;
use crate::{ctx, err};

use super::*;

/// `Number(*obj)`.
#[pyfunction]
#[pyo3(signature = (_cls, *obj))]
pub(crate) fn number_new<'py>(
    _cls: &Bound<'py, PyAny>,
    obj: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    if obj.len() == 2 {
        return rational_new(
            &rational_cls(py)?,
            &obj.get_item(0)?,
            Some(obj.get_item(1)?),
            None,
        );
    }
    if obj.len() == 1 {
        let o = obj.get_item(0)?;
        if o.is_instance(&number_cls(py)?)? {
            return Ok(o);
        }
        if let Ok(s) = o.cast::<PyString>() {
            match s.to_str()?.to_lowercase().as_str() {
                "nan" => return special(py, "nan"),
                "inf" | "+inf" => return special(py, "oo"),
                "-inf" => return special(py, "-oo"),
                _ => {}
            }
            let val = sympify_value(&o)?;
            if val.is_instance(&number_cls(py)?)? {
                return Ok(val);
            }
            return Err(PyValueError::new_err(format!(
                "String \"{}\" does not denote a Number",
                s.to_str()?
            )));
        }
        if o.is_instance_of::<PyInt>() {
            return integer_new(&integer_cls(py)?, &o);
        }
        if let Ok(t) = o.cast::<PyTuple>()
            && t.len() == 2
        {
            return rational_new(
                &rational_cls(py)?,
                &t.get_item(0)?,
                Some(t.get_item(1)?),
                None,
            );
        }
        if o.is_instance_of::<PyFloat>() {
            return float_from(&o, None, None);
        }
    }
    let o = if obj.len() == 1 {
        obj.get_item(0)?
    } else {
        obj.clone().into_any()
    };
    Err(PyTypeError::new_err(format!(
        "expected a number, got {}",
        o.repr()?
    )))
}

/// `Number.__mod__(other)` (`reflected`: `__rmod__`).
#[pyfunction]
pub(crate) fn number_mod<'py>(
    n: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    reflected: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = n.py();
    let Some(other) = strict_or_none(other)? else {
        return Ok(py.NotImplemented().into_bound(py));
    };
    if reflected && !other.is_instance(&number_cls(py)?)? {
        if !other.is_instance(&expr_cls(py)?)? {
            return Ok(py.NotImplemented().into_bound(py));
        }
        return mod_cls(py)?.call1((other, n));
    }
    if !other.is_instance(&expr_cls(py)?)? {
        return Ok(py.NotImplemented().into_bound(py));
    }
    let (a, b) = if reflected {
        (other, n.clone())
    } else {
        (n.clone(), other)
    };
    obj(
        py,
        ctx().number_mod_op(&node(&a)?, &node(&b)?).map_err(err)?,
    )
}

/// `Number.__divmod__(other)` (`reflected`: `__rdivmod__`).
#[pyfunction]
pub(crate) fn number_divmod<'py>(
    n: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    reflected: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = n.py();
    let Some(other) = number_or_none(other)? else {
        return Ok(py.NotImplemented().into_bound(py));
    };
    if reflected {
        return py.import("builtins")?.call_method1("divmod", (other, n));
    }
    let (w, r) = ctx()
        .number_divmod(&node(n)?, &node(&other)?)
        .map_err(err)?;
    let nan = matches!(w.node(), Node::Special(Special::NaN));
    let (w, r) = (obj(py, w)?, obj(py, r)?);
    if nan {
        return Ok(PyTuple::new(py, [w, r])?.into_any());
    }
    tuple_cls(py)?.call1((w, r))
}

/// `GoldenRatio.expand(func=True)`: `1/2 + sqrt(5)/2`.
#[pyfunction]
pub(crate) fn golden_ratio_expanded(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    let half = rational_obj(py, BigInt::one(), BigInt::from(2))?;
    let sqrt5 = int_obj(py, BigInt::from(5))?.pow(&half, py.None())?;
    half.add(half.mul(sqrt5)?)
}

/// `TribonacciConstant.expand(func=True)`:
/// `(1 + cbrt(19 - 3*sqrt(33)) + cbrt(19 + 3*sqrt(33)))/3`.
#[pyfunction]
pub(crate) fn tribonacci_expanded(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    let int = |v: i64| int_obj(py, BigInt::from(v));
    let half = rational_obj(py, BigInt::one(), BigInt::from(2))?;
    let third = rational_obj(py, BigInt::one(), BigInt::from(3))?;
    let root = int(3)?.mul(int(33)?.pow(&half, py.None())?)?;
    let lo = int(19)?.sub(&root)?.pow(&third, py.None())?;
    let hi = int(19)?.add(&root)?.pow(&third, py.None())?;
    int(1)?.add(lo)?.add(hi)?.div(int(3)?)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(number_new, m)?)?;
    m.add_function(wrap_pyfunction!(number_mod, m)?)?;
    m.add_function(wrap_pyfunction!(number_divmod, m)?)?;
    m.add_function(wrap_pyfunction!(golden_ratio_expanded, m)?)?;
    m.add_function(wrap_pyfunction!(tribonacci_expanded, m)?)?;
    Ok(())
}
