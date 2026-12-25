//! Mechanical seed decoding and primitive services on the real host RNG.
use super::host::py_err;
use bela_native::{NativeError, Value};
use bela_ntheory::rng::RandomSource;
use num_bigint::BigInt;
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes, PyFloat, PyInt, PyString};

static METHODS: pyo3::sync::PyOnceLock<[Py<PyAny>; 4]> = pyo3::sync::PyOnceLock::new();
fn base_methods(py: Python<'_>) -> PyResult<&[Py<PyAny>; 4]> {
    METHODS.get_or_try_init(py, || {
        let class = py.import("random")?.getattr("Random")?;
        Ok([
            class.getattr("_randbelow")?.unbind(),
            class.getattr("randint")?.unbind(),
            class.getattr("sample")?.unbind(),
            class.getattr("randrange")?.unbind(),
        ])
    })
}
pub(super) fn initialize(py: Python<'_>) -> PyResult<()> {
    base_methods(py).map(|_| ())
}
fn base_method<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let i = match name {
        "_randbelow" => 0,
        "randint" => 1,
        "sample" => 2,
        "randrange" => 3,
        _ => unreachable!("known random method"),
    };
    Ok(base_methods(py)?[i].bind(py).clone())
}

#[pyclass(
    name = "RandomStream",
    module = "sympy_bela._sympy_bela",
    frozen,
    weakref
)]
pub(super) struct RandomStream {
    pub stream: bela_native::random::Stream,
}

pub(super) fn new(seed: &Bound<'_, PyAny>) -> Result<Value, NativeError> {
    let value = if seed.is_none() {
        Value::None
    } else if seed.is_instance_of::<PyInt>() {
        Value::Int(seed.extract::<BigInt>().map_err(py_err)?.into())
    } else if seed.is_instance_of::<PyFloat>() {
        // CPython seeds floats from their runtime hash cast to size_t.
        // In particular a NaN's hash belongs to the original host object.
        Value::Int(BigInt::from(seed.hash().map_err(py_err)? as u64).into())
    } else if let Ok(s) = seed.cast::<PyString>() {
        Value::str(s.to_str().map_err(py_err)?)
    } else if let Ok(b) = seed.cast::<PyBytes>() {
        Value::Bytes(b.as_bytes().into())
    } else if let Ok(b) = seed.cast::<PyByteArray>() {
        Value::Bytes(b.to_vec().into())
    } else {
        return Err(bela_core::Error::Type(
            "The only supported seed types are:\nNone, int, float, str, bytes, and bytearray."
                .into(),
        )
        .into());
    };
    Ok(Value::Random(bela_native::random::new(&value)?))
}

struct Source<'py> {
    object: Bound<'py, PyAny>,
    custom_below: Option<Bound<'py, PyAny>>,
    active_bits: Option<Bound<'py, PyAny>>,
}
impl RandomSource for Source<'_> {
    type Error = NativeError;
    fn draw(&mut self) -> Result<f64, NativeError> {
        self.object
            .call_method0("random")
            .and_then(|x| x.extract())
            .map_err(py_err)
    }
    fn bits(&mut self, k: u64) -> Result<BigInt, NativeError> {
        let result = if let Some(method) = &self.active_bits {
            method.call1((k,))
        } else {
            self.object.call_method1("getrandbits", (k,))
        };
        result.and_then(|x| x.extract()).map_err(py_err)
    }
    fn index_bits(&mut self, k: u32) -> Result<usize, NativeError> {
        let result = if let Some(method) = &self.active_bits {
            method.call1((k,))
        } else {
            self.object.call_method1("getrandbits", (k,))
        };
        result.and_then(|v| v.extract()).map_err(py_err)
    }
    fn index_below(&mut self, n: usize) -> Result<usize, NativeError> {
        if let Some(method) = &self.custom_below {
            return method.call1((n,)).and_then(|v| v.extract()).map_err(py_err);
        }
        let bits = self
            .object
            .getattr(pyo3::intern!(self.object.py(), "getrandbits"))
            .map_err(py_err)?;
        let previous = self.active_bits.replace(bits);
        let result = bela_ntheory::rng::source_below_index(self, n);
        self.active_bits = previous;
        result
    }
    fn below(&mut self, n: &BigInt) -> Result<BigInt, NativeError> {
        if let Some(method) = &self.custom_below {
            return method
                .call1((n.clone(),))
                .and_then(|v| v.extract())
                .map_err(py_err);
        }
        let bits = self
            .object
            .getattr(pyo3::intern!(self.object.py(), "getrandbits"))
            .map_err(py_err)?;
        let previous = self.active_bits.replace(bits);
        let result = bela_ntheory::rng::source_below(self, n);
        self.active_bits = previous;
        result
    }
    fn take_gaussian(&mut self) -> Result<Option<f64>, NativeError> {
        let value = self
            .object
            .getattr("gauss_next")
            .and_then(|x| x.extract())
            .map_err(py_err)?;
        self.object
            .setattr("gauss_next", self.object.py().None())
            .map_err(py_err)?;
        Ok(value)
    }
    fn store_gaussian(&mut self, value: Option<f64>) -> Result<(), NativeError> {
        self.object.setattr("gauss_next", value).map_err(py_err)
    }
}

pub(super) fn source<'py>(
    object: Bound<'py, PyAny>,
) -> Result<bela_native::runtime_random::Source<'py>, NativeError> {
    if let Ok(stream) = object.cast::<RandomStream>() {
        return bela_native_ntheory_support::random::primitive_source(&Value::Random(
            stream.get().stream.clone(),
        ));
    }
    let method = object
        .getattr(pyo3::intern!(object.py(), "_randbelow"))
        .map_err(py_err)?;
    let function = method
        .getattr(pyo3::intern!(method.py(), "__func__"))
        .unwrap_or_else(|_| method.clone());
    let custom_below = if function.is(&base_method(object.py(), "_randbelow").map_err(py_err)?) {
        None
    } else {
        Some(method)
    };
    Ok(bela_native_ntheory_support::primitive_source::primitive(
        Source {
            object,
            custom_below,
            active_bits: None,
        },
    ))
}

pub(super) fn overridden<'py>(
    object: &Bound<'py, PyAny>,
    name: &str,
) -> Result<Option<Bound<'py, PyAny>>, NativeError> {
    if object.cast::<RandomStream>().is_ok() {
        return Ok(None);
    }
    let method = object.getattr(name).map_err(py_err)?;
    let base = base_method(object.py(), name).map_err(py_err)?;
    let function = method
        .getattr(pyo3::intern!(method.py(), "__func__"))
        .unwrap_or_else(|_| method.clone());
    let mut standard = function.is(&base);
    if standard && name == "randint" {
        let range = object.getattr("randrange").map_err(py_err)?;
        let function = range.getattr("__func__").unwrap_or(range);
        standard = function.is(&base_method(object.py(), "randrange").map_err(py_err)?);
    }
    Ok(if standard { None } else { Some(method) })
}

pub(super) fn overridden_global<'py>(
    module: &Bound<'py, PyAny>,
    owner: &str,
    name: &str,
) -> Result<Option<Bound<'py, PyAny>>, NativeError> {
    let method = module.getattr(name).map_err(py_err)?;
    let standard = method
        .getattr(pyo3::intern!(module.py(), "__func__"))
        .is_ok_and(|f| base_method(module.py(), name).is_ok_and(|base| f.is(&base)));
    let owner = module.getattr(owner).map_err(py_err)?;
    let same_owner = method
        .getattr(pyo3::intern!(module.py(), "__self__"))
        .is_ok_and(|value| value.is(&owner));
    Ok(if standard && same_owner {
        None
    } else {
        Some(method)
    })
}
