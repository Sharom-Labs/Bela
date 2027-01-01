//! `Integer`'s constructor and operators.

use num_bigint::BigInt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::types::{PyBool, PyInt, PyString};

use super::*;

/// `Integer(i)`.
#[pyfunction]
pub(crate) fn integer_new<'py>(
    _cls: &Bound<'py, PyAny>,
    i: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = i.py();
    if let Some(value) = exact_integer(i)? {
        return obj(py, ctx().integer(value));
    }
    let int = py.get_type::<PyInt>();
    let v: BigInt = if let Ok(s) = i.cast::<PyString>() {
        int.call1((s.to_str()?.replace(' ', ""),))?.extract()?
    } else if let Some((p, q)) = ratio(i) {
        bela_native::ops::slim_co1_numbers::truncate(p, &q)
    } else {
        int.call1((i,))?.extract()?
    };
    int_obj(py, v)
}

/// `p` of an Integer, as a Python int.
pub(crate) fn py_int<'py>(n: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    n.getattr("_p")
}

/// `Tuple(*divmod(a, b))` of Python ints.
pub(crate) fn int_divmod<'py>(
    a: &Bound<'py, PyAny>,
    b: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = a.py();
    let (w, r): (BigInt, BigInt) = a.divmod(b)?.extract()?;
    tuple_cls(py)?.call1((int_obj(py, w)?, int_obj(py, r)?))
}

/// `Integer.__divmod__(other)` (`reflected`: `__rdivmod__`).
#[pyfunction]
pub(crate) fn integer_divmod<'py>(
    n: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    reflected: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = n.py();
    if !reflected {
        if other.is_instance(&integer_cls(py)?)? {
            return int_divmod(&py_int(n)?, &py_int(other)?);
        }
        return number_divmod(n, other, false);
    }
    if other.is_instance_of::<PyInt>() && !other.is_instance_of::<PyBool>() {
        return int_divmod(other, &py_int(n)?);
    }
    let Some(number) = number_or_none(other)? else {
        return Err(PyTypeError::new_err(format!(
            "unsupported operand type(s) for divmod(): '{}' and '{}'",
            other.get_type().name()?,
            n.get_type().name()?
        )));
    };
    number_divmod(&number, n, false)
}

/// `Integer.__floordiv__(other)`.
#[pyfunction]
pub(crate) fn integer_floordiv<'py>(
    n: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = n.py();
    let Some(other) = strict_or_none(other)? else {
        return Ok(py.NotImplemented().into_bound(py));
    };
    if !other.is_instance(&expr_cls(py)?)? {
        return Ok(py.NotImplemented().into_bound(py));
    }
    if other.is_instance(&integer_cls(py)?)? {
        return int_obj(py, py_int(n)?.floor_div(py_int(&other)?)?.extract()?);
    }
    py.import("builtins")?
        .call_method1("divmod", (n, other))?
        .get_item(0)
}

/// `Integer.__rfloordiv__(other)`.
#[pyfunction]
pub(crate) fn integer_rfloordiv<'py>(
    n: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = n.py();
    // A Rational, float, or Decimal keeps its fraction: -3/4 // 1 is -1.
    if exact_integer(other)?.is_none()
        && let Some(number) = strict_or_none(other)?
        && number.is_instance(&number_cls(py)?)?
        && !number.is_instance(&integer_cls(py)?)?
        && node(&number)?.as_number().is_some()
    {
        return number_divmod(&number, n, false)?.get_item(0);
    }
    let other = integer_new(&integer_cls(py)?, other)?;
    int_obj(py, py_int(&other)?.floor_div(py_int(n)?)?.extract()?)
}

/// `Integer.__and__(other)` and the other bitwise operators, by name
/// (`and`, `or`, `xor`, `lshift`, `rshift`); `reflected` for `__rand__`
/// and the others.
#[pyfunction]
pub(crate) fn integer_bitop<'py>(
    n: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &str,
    reflected: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = n.py();
    let int = py.get_type::<PyInt>();
    if other.is_instance_of::<PyBool>()
        || !(other.is_instance_of::<PyInt>() || other.is_instance(&integer_cls(py)?)?)
    {
        return Ok(py.NotImplemented().into_bound(py));
    }
    let a = int.call1((n,))?;
    let b = int.call1((other,))?;
    let (a, b) = if reflected { (b, a) } else { (a, b) };
    let v = match op {
        "and" => a.bitand(b)?,
        "or" => a.bitor(b)?,
        "xor" => a.bitxor(b)?,
        "lshift" => a.lshift(b)?,
        "rshift" => a.rshift(b)?,
        _ => return Err(PyValueError::new_err(format!("unknown operator {op}"))),
    };
    int_obj(py, v.extract()?)
}

/// `Integer.__invert__()`: `~n`.
#[pyfunction]
pub(crate) fn integer_invert<'py>(n: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let v = integer_value(n).ok_or_else(|| PyTypeError::new_err("expected an Integer"))?;
    int_obj(n.py(), -v - 1)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(integer_new, m)?)?;
    m.add_function(wrap_pyfunction!(integer_divmod, m)?)?;
    m.add_function(wrap_pyfunction!(integer_floordiv, m)?)?;
    m.add_function(wrap_pyfunction!(integer_rfloordiv, m)?)?;
    m.add_function(wrap_pyfunction!(integer_bitop, m)?)?;
    m.add_function(wrap_pyfunction!(integer_invert, m)?)?;
    Ok(())
}
