//! `intervalMembership`: the three-valued result of comparing intervals, a
//! pair (truth of the comparison, validity of the operands).
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyTuple};

/// SymPy's `fuzzy_bool`: `None` and anything not equal to a bool is
/// unknown.
pub(crate) fn fuzzy_bool(x: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    if x.is_none() {
        return Ok(None);
    }
    let py = x.py();
    if x.eq(PyBool::new(py, true))? {
        Ok(Some(true))
    } else if x.eq(PyBool::new(py, false))? {
        Ok(Some(false))
    } else {
        Ok(None)
    }
}

/// `fuzzy_and` over already-fuzzy values.
use bela_plotting::intervalmath::fuzzy_and as and;

/// `fuzzy_not(v)`: `None` stays unknown, anything else is `not v`.
fn not(v: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    if v.is_none() {
        Ok(None)
    } else {
        Ok(Some(!v.is_truthy()?))
    }
}

/// A fuzzy value as Python's `True`/`False`/`None`.
pub(crate) fn to_py(py: Python<'_>, v: Option<bool>) -> Py<PyAny> {
    match v {
        Some(b) => PyBool::new(py, b).to_owned().into_any().unbind(),
        None => py.None(),
    }
}

#[pyclass(
    name = "intervalMembership",
    module = "sympy_bela.plotting.intervalmath.interval_membership"
)]
pub(crate) struct IntervalMembership {
    a: Py<PyAny>,
    b: Py<PyAny>,
}

impl IntervalMembership {
    pub(crate) fn of(py: Python<'_>, a: Option<bool>, b: Option<bool>) -> Self {
        IntervalMembership {
            a: to_py(py, a),
            b: to_py(py, b),
        }
    }

    fn pair<'py>(&self, py: Python<'py>) -> (Bound<'py, PyAny>, Bound<'py, PyAny>) {
        (self.a.bind(py).clone(), self.b.bind(py).clone())
    }

    fn other<'py>(other: &Bound<'py, PyAny>) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        match other.cast::<IntervalMembership>() {
            Ok(o) => Ok(o.borrow().pair(other.py())),
            Err(_) => Err(PyValueError::new_err(format!(
                "The comparison is not supported for {}.",
                other.str()?
            ))),
        }
    }
}

#[pymethods]
impl IntervalMembership {
    #[new]
    fn new(a: Py<PyAny>, b: Py<PyAny>) -> Self {
        IntervalMembership { a, b }
    }

    #[getter]
    fn _wrapped<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, [&self.a, &self.b])
    }

    fn __getitem__<'py>(&self, i: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = i.py();
        match self._wrapped(py)?.as_any().get_item(i) {
            Err(e) if e.is_instance_of::<PyIndexError>(py) => Err(PyIndexError::new_err(format!(
                "{} must be a valid indexing for the 2-tuple.",
                i.str()?
            ))),
            r => r,
        }
    }

    fn __len__(&self) -> usize {
        2
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(self._wrapped(py)?.as_any().try_iter()?.into_any())
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        let (a, b) = self.pair(py);
        Ok(format!("intervalMembership({}, {})", a.str()?, b.str()?))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.__str__(py)
    }

    fn __and__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = other.py();
        let (a1, b1) = self.pair(py);
        let (a2, b2) = Self::other(other)?;
        Ok(Self::of(
            py,
            and(&[fuzzy_bool(&a1)?, fuzzy_bool(&a2)?]),
            and(&[fuzzy_bool(&b1)?, fuzzy_bool(&b2)?]),
        ))
    }

    fn __or__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = other.py();
        let (a1, b1) = self.pair(py);
        let (a2, b2) = Self::other(other)?;
        // fuzzy_or(args) == fuzzy_not(fuzzy_and(fuzzy_not(a) for a in args))
        let n = and(&[not(&a1)?, not(&a2)?]).map(|v| !v);
        Ok(Self::of(py, n, and(&[fuzzy_bool(&b1)?, fuzzy_bool(&b2)?])))
    }

    fn __invert__(&self, py: Python<'_>) -> PyResult<Self> {
        let (a, b) = self.pair(py);
        Ok(IntervalMembership {
            a: to_py(py, not(&a)?),
            b: b.unbind(),
        })
    }

    fn __xor__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = other.py();
        let (a1, b1) = self.pair(py);
        let (a2, b2) = Self::other(other)?;
        let mut t = 0;
        let mut x = Some(false);
        for v in [fuzzy_bool(&a1)?, fuzzy_bool(&a2)?] {
            match v {
                Some(true) => t += 1,
                Some(false) => {}
                None => x = None,
            }
        }
        if x.is_some() {
            x = Some(t % 2 == 1);
        }
        Ok(Self::of(py, x, and(&[fuzzy_bool(&b1)?, fuzzy_bool(&b2)?])))
    }

    fn __eq__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self._wrapped(other.py())?
            .as_any()
            .rich_compare(other, pyo3::basic::CompareOp::Eq)
    }

    fn __ne__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self._wrapped(other.py())?
            .as_any()
            .rich_compare(other, pyo3::basic::CompareOp::Ne)
    }
}
