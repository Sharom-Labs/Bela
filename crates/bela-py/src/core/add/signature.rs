//! cacheit's raw typed call key, kept separate from mathematical operands.
use crate::PyExpr;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyString, PyTuple};
use std::any::Any;
use std::sync::Arc;
use bela_core::{AssocSignature, AssocSignatureKey};

struct Signature {
    value: Py<PyAny>,
    hash: u64,
}

impl AssocSignatureKey for Signature {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn hash_value(&self) -> u64 {
        self.hash
    }
    fn equals(&self, other: &dyn AssocSignatureKey) -> bela_core::Result<bool> {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return Ok(false);
        };
        crate::host_attach(|py| self.value.bind(py).eq(other.value.bind(py))).map_err(|error| {
            crate::stash(error);
            bela_core::Error::Unsupported("a Python cache-key comparison failed".into())
        })
    }
}

fn eligible(value: &Bound<'_, PyAny>) -> bool {
    if let Ok(e) = value.cast::<PyExpr>() {
        return !e.get().inner.has_opaque();
    }
    if value.is_none()
        || value.is_exact_instance_of::<PyBool>()
        || value.is_exact_instance_of::<PyInt>()
        || value.is_exact_instance_of::<PyFloat>()
        || value.is_exact_instance_of::<PyString>()
    {
        return true;
    }
    value
        .cast_exact::<PyTuple>()
        .is_ok_and(|items| items.iter().all(|v| eligible(&v)))
}

pub(super) fn signature(
    cls: &Bound<'_, PyAny>,
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
    mul: bool,
) -> PyResult<AssocSignature> {
    let py = cls.py();
    if !args.iter().all(|v| eligible(&v))
        || kwargs.is_some_and(|kw| kw.values().iter().any(|v| !eligible(&v)))
    {
        return Ok(AssocSignature::Uncached);
    }
    let standard = if mul {
        super::super::classes::mul(py)?
    } else {
        super::super::classes::add(py)?
    };
    if !cls.is(&standard) {
        return Ok(AssocSignature::Uncached);
    }
    if kwargs.is_none_or(|kw| kw.is_empty()) && args.iter().all(|v| v.cast::<PyExpr>().is_ok()) {
        return Ok(AssocSignature::Default);
    }
    let mut names_values = Vec::new();
    let mut types: Vec<Bound<'_, PyAny>> = vec![cls.get_type().into_any()];
    types.extend(args.iter().map(|a| a.get_type().into_any()));
    if let Some(kwargs) = kwargs {
        for (name, value) in kwargs.iter() {
            types.push(value.get_type().into_any());
            names_values.push(name);
            names_values.push(value);
        }
    }
    let payload = PyTuple::new(
        py,
        [
            cls.clone(),
            args.clone().into_any(),
            PyTuple::new(py, names_values)?.into_any(),
            PyTuple::new(py, types)?.into_any(),
        ],
    )?;
    let hash = match payload.hash() {
        Ok(hash) => hash as u64,
        Err(error) => {
            // cacheit's wrapper retries unhashable calls without caching.
            let error_args = error.value(py).getattr("args")?.cast_into::<PyTuple>()?;
            let unhashable = error.is_instance_of::<pyo3::exceptions::PyTypeError>(py)
                && !error_args.is_empty()
                && error_args
                    .get_item(0)?
                    .extract::<String>()?
                    .starts_with("unhashable type:");
            if unhashable {
                return Ok(AssocSignature::Uncached);
            }
            return Err(error);
        }
    };
    Ok(AssocSignature::Host(Arc::new(Signature {
        value: payload.into_any().unbind(),
        hash,
    })))
}
