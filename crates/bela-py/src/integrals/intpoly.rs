//! Bindings for `bela_geometry::intpoly`, used by
//! shared primitive-record codec ([`Pv`]), keeping Python's
//! `int`, `float`, `tuple`, `list` and `dict` apart from SymPy objects.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyFrozenSet, PyInt, PyList, PySet, PyString, PyTuple};
use bela_core::number::Integer;
use bela_geometry::intpoly::Pv;

use crate::{Out, convert};

/// A Python value as a [`Pv`].
pub(crate) fn pv(o: &Bound<'_, PyAny>) -> PyResult<Pv> {
    if o.is_none() {
        return Ok(Pv::None);
    }
    if o.is_instance_of::<PyBool>() {
        return Ok(Pv::Bool(o.extract()?));
    }
    if o.is_instance_of::<PyInt>() {
        return Ok(Pv::Int(Integer::from_big(crate::pyint::big_from_py(o)?)));
    }
    if o.is_instance_of::<PyFloat>() {
        return Ok(Pv::Float(o.extract()?));
    }
    if let Ok(s) = o.cast::<PyString>() {
        return Ok(Pv::Str(s.to_string()));
    }
    let items =
        |o: &Bound<'_, PyAny>| -> PyResult<Vec<Pv>> { o.try_iter()?.map(|x| pv(&x?)).collect() };
    if o.is_instance_of::<PyTuple>() {
        return Ok(Pv::Tuple(items(o)?));
    }
    if o.is_instance_of::<PyList>() {
        return Ok(Pv::List(items(o)?));
    }
    if o.is_instance_of::<PySet>() || o.is_instance_of::<PyFrozenSet>() {
        return Ok(Pv::Set(items(o)?));
    }
    if let Ok(d) = o.cast::<PyDict>() {
        let mut out = vec![];
        for (k, v) in d.iter() {
            out.push((pv(&k)?, pv(&v)?));
        }
        return Ok(Pv::Dict(out));
    }
    if let Some(e) = convert(o)? {
        return Ok(Pv::E(e));
    }
    Ok(Pv::Other(
        o.get_type()
            .name()
            .map_or_else(|_| "object".into(), |n| n.to_string()),
    ))
}

/// A [`Pv`] as a Python value.
pub(crate) fn py_of<'py>(py: Python<'py>, v: Pv) -> PyResult<Bound<'py, PyAny>> {
    let all = |v: Vec<Pv>| -> PyResult<Vec<Bound<'py, PyAny>>> {
        v.into_iter().map(|x| py_of(py, x)).collect()
    };
    Ok(match v {
        Pv::None | Pv::Other(_) => py.None().into_bound(py),
        Pv::Bool(b) => b.into_bound_py_any(py)?,
        Pv::Int(i) => crate::pyint::big_to_py(py, &i.to_big())?,
        Pv::Float(f) => f.into_bound_py_any(py)?,
        Pv::Str(s) => s.into_bound_py_any(py)?,
        Pv::E(e) => Out(e).into_bound_py_any(py)?,
        Pv::Tuple(v) => PyTuple::new(py, all(v)?)?.into_any(),
        Pv::List(v) => PyList::new(py, all(v)?)?.into_any(),
        Pv::Set(v) => PySet::new(py, &all(v)?)?.into_any(),
        Pv::Dict(v) => {
            let d = PyDict::new(py);
            for (k, x) in v {
                d.set_item(py_of(py, k)?, py_of(py, x)?)?;
            }
            d.into_any()
        }
    })
}
