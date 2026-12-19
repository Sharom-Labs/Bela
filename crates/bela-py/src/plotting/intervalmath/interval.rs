//! The `interval` class over the engine's `bela_plotting` interval: its
//! constructor, Python operators and the powers, whose Python float
//! results (complex for a negative base) the class keeps.
use pyo3::exceptions::{PyValueError, PyZeroDivisionError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyTuple};
use bela_plotting::intervalmath::{self as im, ZeroDivision};

use super::membership::{IntervalMembership, to_py};

#[pyclass(
    name = "interval",
    module = "sympy_bela.plotting.intervalmath.interval_arithmetic"
)]
#[derive(Clone)]
pub(crate) struct Interval(pub(crate) im::Interval);

/// Python's `ZeroDivisionError` of the engine's float division.
pub(crate) fn zerodiv(e: ZeroDivision) -> PyErr {
    PyZeroDivisionError::new_err(e.0)
}

/// `isinstance(x, (int, float))`.
pub(crate) fn is_num(x: &Bound<'_, PyAny>) -> bool {
    x.is_instance_of::<PyInt>() || x.is_instance_of::<PyFloat>()
}

/// A Python number as the float Python's mixed arithmetic would use.
pub(crate) fn num(x: &Bound<'_, PyAny>) -> PyResult<f64> {
    x.extract::<f64>()
}

/// Python's `float(x)`.
fn float(x: &Bound<'_, PyAny>) -> PyResult<f64> {
    x.py().get_type::<PyFloat>().call1((x,))?.extract()
}

fn fuzzy(v: &Bound<'_, PyAny>) -> Option<bool> {
    if v.is_none() {
        None
    } else {
        Some(v.is_truthy().unwrap_or(true))
    }
}

impl Interval {
    pub(crate) fn everything(is_valid: Option<bool>) -> Self {
        Interval(im::Interval::everything(is_valid))
    }

    fn obj(self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Py::new(py, self)?.into_any())
    }

    fn engine_obj(i: im::Interval, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Interval(i).obj(py)
    }

    fn member(py: Python<'_>, a: Option<bool>, b: Option<bool>) -> PyResult<Py<PyAny>> {
        Ok(Py::new(py, IntervalMembership::of(py, a, b))?.into_any())
    }

    /// An interval from two Python power results (floats, or complexes that
    /// `float()` rejects as SymPy's constructor does).
    fn from_objs(
        a: &Bound<'_, PyAny>,
        b: &Bound<'_, PyAny>,
        is_valid: Option<bool>,
    ) -> PyResult<Self> {
        // Exact floats have no comparison/conversion hooks to preserve.
        if a.is_exact_instance_of::<PyFloat>() && b.is_exact_instance_of::<PyFloat>() {
            return Ok(Interval(im::Interval::new2(
                a.extract()?,
                b.extract()?,
                is_valid,
            )));
        }
        let py = a.py();
        let (a, b) = (
            crate::native::retained_value(a),
            crate::native::retained_value(b),
        );
        crate::native::with_ctx(py, |c| {
            bela_native::ops::interval_power::ordered(c, &a, &b, is_valid)
        })
        .map(Interval)
    }

    /// Typed boundary to the shared interval power/coercion policy.
    pub(crate) fn pow(&self, other: &Bound<'_, PyAny>) -> PyResult<Option<Self>> {
        let py = other.py();
        // Canonical integers need no runtime hooks or live nsimplify lookup.
        if self.0.is_valid == Some(true)
            && (other.is_exact_instance_of::<PyInt>() || other.is_exact_instance_of::<PyBool>())
        {
            let value = crate::native::convert::to_value(other)?;
            let ctx = bela_native::Ctx::new(crate::ctx(), &bela_native::NativeHost);
            let result = bela_native::ops::interval_power::power(&ctx, &self.0, &value)
                .map_err(|e| crate::native::error(py, e))?;
            crate::take_callback_error()?;
            return Ok(result.map(Interval));
        }
        let other = crate::native::retained_value(other);
        crate::native::with_ctx(py, |c| {
            bela_native::ops::interval_power::power(c, &self.0, &other)
        })
        .map(|r| r.map(Interval))
    }

    pub(crate) fn rpow_num(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = other.py();
        let other = crate::native::retained_value(other);
        crate::native::with_ctx(py, |c| {
            bela_native::ops::interval_power::reflected(c, &self.0, &other)
        })
        .map(|r| Interval(r.expect("numeric reflected power")))
    }

    /// A comparison with a number (`num_cmp`, validity `self`'s) or an
    /// interval (`iv_cmp`: the truth and validity); `None` for other types.
    fn compare(
        &self,
        other: &Bound<'_, PyAny>,
        num_cmp: fn(&im::Interval, f64) -> Option<bool>,
        iv_cmp: fn(&im::Interval, &im::Interval) -> (Option<bool>, Option<bool>),
    ) -> PyResult<Option<Py<PyAny>>> {
        let py = other.py();
        if is_num(other) {
            let r = num_cmp(&self.0, num(other)?);
            Self::member(py, r, self.0.is_valid).map(Some)
        } else if let Ok(o) = other.cast::<Interval>() {
            let (r, v) = iv_cmp(&self.0, &o.borrow().0);
            Self::member(py, r, v).map(Some)
        } else {
            Ok(None)
        }
    }
}

#[pymethods]
impl Interval {
    #[new]
    #[pyo3(signature = (*args, **kwargs), text_signature = "(*args, is_valid=True, **kwargs)")]
    fn py_new(args: &Bound<'_, PyTuple>, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Self> {
        let is_valid = match kwargs
            .map(|k| k.get_item("is_valid"))
            .transpose()?
            .flatten()
        {
            None => Some(true),
            Some(v) => fuzzy(&v),
        };
        match args.len() {
            1 => {
                let a = args.get_item(0)?;
                let (start, end) = if let Ok(i) = a.cast::<Interval>() {
                    let i = i.borrow();
                    (i.0.start, i.0.end)
                } else {
                    let f = float(&a)?;
                    (f, f)
                };
                Ok(Interval(im::Interval {
                    start,
                    end,
                    is_valid,
                }))
            }
            2 => {
                let (a, b) = (args.get_item(0)?, args.get_item(1)?);
                Self::from_objs(&a, &b, is_valid)
            }
            _ => Err(PyValueError::new_err(
                "interval takes a maximum of two float values as arguments",
            )),
        }
    }

    #[getter]
    fn get_start(&self) -> f64 {
        self.0.start
    }

    #[setter]
    fn set_start(&mut self, v: f64) {
        self.0.start = v;
    }

    #[getter]
    fn get_end(&self) -> f64 {
        self.0.end
    }

    #[setter]
    fn set_end(&mut self, v: f64) {
        self.0.end = v;
    }

    #[getter]
    fn get_is_valid(&self, py: Python<'_>) -> Py<PyAny> {
        to_py(py, self.0.is_valid)
    }

    #[setter]
    fn set_is_valid(&mut self, v: &Bound<'_, PyAny>) {
        self.0.is_valid = fuzzy(v);
    }

    #[getter]
    fn mid(&self) -> f64 {
        self.0.mid()
    }

    #[getter]
    fn width(&self) -> f64 {
        self.0.width()
    }

    fn __repr__(&self) -> String {
        self.0.repr()
    }

    fn __str__(&self) -> String {
        self.0.str()
    }

    fn __lt__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let r = self.compare(other, im::Interval::lt_num, |a, o| (a.lt(o), a.valid2(o)))?;
        Ok(r.unwrap_or_else(|| other.py().NotImplemented()))
    }

    fn __gt__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let r = self.compare(other, im::Interval::gt_num, |a, o| (o.lt(a), o.valid2(a)))?;
        Ok(r.unwrap_or_else(|| other.py().NotImplemented()))
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let r = self.compare(other, im::Interval::eq_num, |a, o| (a.eq(o), a.valid2(o)))?;
        Ok(r.unwrap_or_else(|| other.py().NotImplemented()))
    }

    fn __ne__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let r = self.compare(
            other,
            |a, x| a.eq_num(x).map(|b| !b),
            |a, o| (a.eq(o).map(|b| !b), a.valid2(o)),
        )?;
        Ok(r.unwrap_or_else(|| other.py().NotImplemented()))
    }

    fn __le__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let r = self.compare(other, im::Interval::le_num, |a, o| (a.le(o), a.valid2(o)))?;
        Ok(r.unwrap_or_else(|| other.py().NotImplemented()))
    }

    fn __ge__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let r = self.compare(other, im::Interval::ge_num, |a, o| (o.le(a), o.valid2(a)))?;
        // The source falls off its branches here, returning None.
        Ok(r.unwrap_or_else(|| other.py().None()))
    }

    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if is_num(other) {
            Self::engine_obj(self.0.add_num(num(other)?), py)
        } else if let Ok(o) = other.cast::<Interval>() {
            Self::engine_obj(self.0.add(&o.borrow().0), py)
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.__add__(other)
    }

    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if is_num(other) {
            Self::engine_obj(self.0.sub_num(num(other)?), py)
        } else if let Ok(o) = other.cast::<Interval>() {
            Self::engine_obj(self.0.sub(&o.borrow().0), py)
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if is_num(other) {
            Self::engine_obj(self.0.rsub_num(num(other)?), py)
        } else if let Ok(o) = other.cast::<Interval>() {
            Self::engine_obj(o.borrow().0.sub(&self.0), py)
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Self::engine_obj(self.0.neg(), py)
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if let Ok(o) = other.cast::<Interval>() {
            Self::engine_obj(self.0.mul(&o.borrow().0), py)
        } else if is_num(other) {
            Self::engine_obj(self.0.mul_num(num(other)?), py)
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.__mul__(other)
    }

    fn __contains__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        if is_num(other) {
            return Ok(self.0.contains_num(num(other)?));
        }
        let s: f64 = other.getattr("start")?.extract()?;
        // (False for NaN, as Python's `not start <= s`.)
        if !matches!(
            self.0.start.partial_cmp(&s),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ) {
            return Ok(false);
        }
        let e: f64 = other.getattr("end")?.extract()?;
        Ok(e <= self.0.end)
    }

    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if self.0.is_valid != Some(true) {
            return Self::everything(self.0.is_valid).obj(py);
        }
        if is_num(other) {
            Self::engine_obj(self.0.div_num(num(other)?).map_err(zerodiv)?, py)
        } else if let Ok(o) = other.cast::<Interval>() {
            Self::engine_obj(self.0.div(&o.borrow().0).map_err(zerodiv)?, py)
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __rtruediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if is_num(other) {
            let p = im::Interval::point(float(other)?);
            Self::engine_obj(p.div(&self.0).map_err(zerodiv)?, py)
        } else if let Ok(o) = other.cast::<Interval>() {
            Self::engine_obj(o.borrow().0.div(&self.0).map_err(zerodiv)?, py)
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __pow__(
        &self,
        other: &Bound<'_, PyAny>,
        _modulo: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        match self.pow(other)? {
            Some(i) => i.obj(py),
            None => Ok(py.NotImplemented()),
        }
    }

    fn __rpow__(
        &self,
        other: &Bound<'_, PyAny>,
        _modulo: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if is_num(other) {
            self.rpow_num(other)?.obj(py)
        } else if let Ok(o) = other.cast::<Interval>() {
            match o.borrow().pow(self.clone().obj(py)?.bind(py))? {
                Some(i) => i.obj(py),
                None => Ok(py.NotImplemented()),
            }
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        PyTuple::new(
            py,
            [
                to_py(py, self.0.is_valid),
                PyFloat::new(py, self.0.start).into_any().unbind(),
                PyFloat::new(py, self.0.end).into_any().unbind(),
            ],
        )?
        .hash()
    }
}
