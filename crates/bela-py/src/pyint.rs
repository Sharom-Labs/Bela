//! Python `int` <-> `BigInt` with a machine-word fast path.
//!
//! The extension is built for the limited API (abi3), where PyO3 converts
//! every `BigInt` through `int.to_bytes`/`int.from_bytes`, even 3. Values
//! that fit an `i64` go through `PyLong_FromLongLong` and
//! `PyLong_AsLongLongAndOverflow` (both in the limited API) instead.

use num_bigint::BigInt;
use num_traits::ToPrimitive as _;
use pyo3::prelude::*;
use pyo3::types::PyInt;

/// The Python `int` of `n`.
pub(crate) fn big_to_py<'py>(py: Python<'py>, n: &BigInt) -> PyResult<Bound<'py, PyAny>> {
    match n.to_i64() {
        Some(v) => Ok(v.into_pyobject(py)?.into_any()),
        None => Ok(n.into_pyobject(py)?.into_any()),
    }
}

/// The value of a Python `int` (or of an object with `__index__`).
pub(crate) fn big_from_py(ob: &Bound<'_, PyAny>) -> PyResult<BigInt> {
    if ob.is_instance_of::<PyInt>() {
        let mut overflow = 0;
        // SAFETY: `ob` is an int (or a subclass, read without hooks as
        // PyO3's own conversion does) and the GIL is held; an overflow is
        // reported in `overflow` without an exception.
        let v = unsafe { pyo3::ffi::PyLong_AsLongLongAndOverflow(ob.as_ptr(), &mut overflow) };
        if overflow == 0 && !(v == -1 && PyErr::occurred(ob.py())) {
            return Ok(BigInt::from(v));
        }
    }
    ob.extract::<BigInt>()
}

/// A `BigInt` argument or result that converts through [`big_from_py`]
/// and [`big_to_py`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Int(pub BigInt);

impl<'a, 'py> FromPyObject<'a, 'py> for Int {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Int> {
        big_from_py(&ob).map(Int)
    }
}

impl<'py> IntoPyObject<'py> for Int {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        big_to_py(py, &self.0)
    }
}

impl std::ops::Deref for Int {
    type Target = BigInt;
    fn deref(&self) -> &BigInt {
        &self.0
    }
}

/// A value converted to Python as PyO3 converts it (lists, tuples, None),
/// but with every `BigInt` inside it through [`big_to_py`].
pub(crate) trait ToPyFast {
    fn to_py_fast<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

impl ToPyFast for BigInt {
    fn to_py_fast<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        big_to_py(py, &self)
    }
}

impl ToPyFast for Int {
    fn to_py_fast<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        big_to_py(py, &self.0)
    }
}

macro_rules! plain_to_py_fast {
    ($($t:ty),*) => {$(
        impl ToPyFast for $t {
            fn to_py_fast<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                Ok(self.into_pyobject(py)?.to_owned().into_any())
            }
        }
    )*};
}
plain_to_py_fast!(bool, i32, i64, u32, u64, usize, String);

impl<T: ToPyFast> ToPyFast for Option<T> {
    fn to_py_fast<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Some(v) => v.to_py_fast(py),
            None => Ok(py.None().into_bound(py)),
        }
    }
}

impl<T: ToPyFast> ToPyFast for Vec<T> {
    fn to_py_fast<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let items = self
            .into_iter()
            .map(|v| v.to_py_fast(py))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(pyo3::types::PyList::new(py, items)?.into_any())
    }
}

macro_rules! tuple_to_py_fast {
    ($($n:ident $i:tt),*) => {
        impl<$($n: ToPyFast),*> ToPyFast for ($($n,)*) {
            fn to_py_fast<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let items = [$(self.$i.to_py_fast(py)?),*];
                Ok(pyo3::types::PyTuple::new(py, items)?.into_any())
            }
        }
    };
}
tuple_to_py_fast!(A 0, B 1);
tuple_to_py_fast!(A 0, B 1, C 2);
tuple_to_py_fast!(A 0, B 1, C 2, D 3);

/// A result converted through [`ToPyFast`]: `Ints(vec_of_bigints)`.
pub(crate) struct Ints<T>(pub T);

impl<'py, T: ToPyFast> IntoPyObject<'py> for Ints<T> {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.0.to_py_fast(py)
    }
}
