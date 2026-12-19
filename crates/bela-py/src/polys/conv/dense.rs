//! Dense polynomials as Python lists (`[1, 2]` for `x + 2`, `[[1], []]`
//! for `x` in `K[x, y]`) and back, and the conversion of the dense
//! functions' results.

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use bela_polys::densebasic::{Dmp, NINF};
use bela_polys::domain::{Coef, Dom};

use super::coef::{coef_in, coef_out_ctx};

fn map_items<'py, T>(
    obj: &Bound<'py, PyAny>,
    mut f: impl FnMut(Bound<'py, PyAny>) -> PyResult<T>,
) -> PyResult<Vec<T>> {
    // collect::<Result<Vec<_>, _>>() loses the exact size hint. Dense
    // polynomials contain many one-element lists: reserve their actual
    // lengths rather than allocating Vec's minimum capacity at each node.
    if let Ok(l) = obj.cast::<PyList>() {
        let mut out = Vec::with_capacity(l.len());
        for item in l.iter() {
            out.push(f(item)?);
        }
        return Ok(out);
    }
    if let Ok(t) = obj.cast::<PyTuple>() {
        let mut out = Vec::with_capacity(t.len());
        for item in t.iter() {
            out.push(f(item)?);
        }
        return Ok(out);
    }
    Err(PyTypeError::new_err(format!(
        "expected a list of coefficients, got {}",
        obj.repr()?
    )))
}

/// A univariate polynomial over `k`.
pub fn dup_in(obj: &Bound<'_, PyAny>, k: &Dom) -> PyResult<Vec<Coef>> {
    map_items(obj, |c| coef_in(&c, k))
}

/// A polynomial in `u + 1` variables over `k`.
pub fn dmp_in(obj: &Bound<'_, PyAny>, u: usize, k: &Dom) -> PyResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_in(obj, k)?));
    }
    // A coefficient where a polynomial is due (SymPy's functions never
    // look at it when the degrees decide the result) stands for itself.
    Ok(Dmp::N(map_items(obj, |c| {
        // Check the container type without materializing and discarding a
        // second Vec of its children at every level of the polynomial.
        if c.is_instance_of::<PyList>() || c.is_instance_of::<PyTuple>() {
            dmp_in(&c, u - 1, k)
        } else {
            Ok(bela_polys::densebasic::dmp_ground(&coef_in(&c, k)?, u - 1))
        }
    })?))
}

/// A Python result of a dense function.
pub trait Py2: Sized {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>>;
}

impl Py2 for Coef {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        coef_out_ctx(py, &self)
    }
}

impl Py2 for Dmp {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Dmp::L(v) => v.py(py),
            Dmp::N(v) => v.py(py),
        }
    }
}

impl<T: Py2> Py2 for Vec<T> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let mut items = Vec::with_capacity(self.len());
        for x in self {
            items.push(x.py(py)?);
        }
        Ok(PyList::new(py, items)?.into_any())
    }
}

/// A Python `tuple` of the items.
pub struct Tup<T>(pub Vec<T>);

impl<T: Py2> Py2 for Tup<T> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let items = self
            .0
            .into_iter()
            .map(|x| x.py(py))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, items)?.into_any())
    }
}

impl Py2 for Dom {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        super::dom_to_py(py, &self)
    }
}

/// A degree: an `int`, or `ninf` (`float('-inf')`) for the zero polynomial.
pub struct Deg(pub i64);

impl Py2 for Deg {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if self.0 == NINF {
            return Ok(super::ninf(py).clone());
        }
        self.0.into_bound_py_any(py)
    }
}

macro_rules! py2_plain {
    ($($t:ty),*) => {$(
        impl Py2 for $t {
            fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                self.into_bound_py_any(py)
            }
        }
    )*};
}

py2_plain!(bool, usize, u64, i64, num_bigint::BigInt);

impl<'a> Py2 for Bound<'a, PyAny> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(self.unbind().into_bound(py))
    }
}

macro_rules! py2_tuple {
    ($($n:ident),*) => {
        #[allow(non_snake_case)]
        impl<$($n: Py2),*> Py2 for ($($n,)*) {
            fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let ($($n,)*) = self;
                Ok(PyTuple::new(py, [$($n.py(py)?),*])?.into_any())
            }
        }
    };
}

py2_tuple!(A, B);
py2_tuple!(A, B, C);
py2_tuple!(A, B, C, D);

impl<T: Py2> Py2 for bela_polys::domain::PResult<T> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.map_err(crate::polys::errors::perr)?.py(py)
    }
}

impl<T: Py2> Py2 for Option<T> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Some(x) => x.py(py),
            None => Ok(py.None().into_bound(py)),
        }
    }
}

impl<T: Py2> Py2 for PyResult<T> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self?.py(py)
    }
}
