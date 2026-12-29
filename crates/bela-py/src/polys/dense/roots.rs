//! `sympy.polys.rootisolation`: the shared table's operations
//! (`bela_native::ops::polys::dense::roots`), and the interval objects
//! of `blackbox=True` (`RealInterval`, `ComplexInterval`: the Python
//! host's `root_interval`).

use bela_polys::domain::{Coef, Dom};
use bela_polys_roots::{self as ri, ComplexInterval, RealInterval};
use num_rational::BigRational;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use crate::polys::conv::{Py2, coef_in};
use crate::polys::errors::perr;

/// Where the one `ZZ` and the one `QQ` are, which `interval.dom` returns.
const DOMAINS: &str = "sympy_bela.polys.domains";

/// A rational argument (`eps`, `inf`, `sup`, an endpoint).
fn rat(x: Option<&Bound<'_, PyAny>>) -> PyResult<Option<BigRational>> {
    let Some(x) = x.filter(|x| !x.is_none()) else {
        return Ok(None);
    };
    match coef_in(x, &Dom::QQ)? {
        Coef::Rat(q) => Ok(Some(q)),
        Coef::Int(n) => Ok(Some(BigRational::from_integer(n))),
        _ => unreachable!("an element of QQ"),
    }
}

fn rat1(x: &Bound<'_, PyAny>) -> PyResult<BigRational> {
    Ok(rat(Some(x))?.expect("not None"))
}

/// A complex point `(re, im)`.
fn point(x: Option<&Bound<'_, PyAny>>) -> PyResult<Option<ri::Point>> {
    let Some(x) = x.filter(|x| !x.is_none()) else {
        return Ok(None);
    };
    Ok(Some((rat1(&x.get_item(0)?)?, rat1(&x.get_item(1)?)?)))
}

/// An element of `QQ`.
pub struct Q(pub BigRational);

impl Py2 for Q {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Coef::Rat(self.0).py(py)
    }
}

fn q2(i: ri::Interval) -> (Q, Q) {
    (Q(i.0), Q(i.1))
}

fn qp(p: ri::Point) -> (Q, Q) {
    (Q(p.0), Q(p.1))
}

fn rect((a, b): (ri::Point, ri::Point)) -> ((Q, Q), (Q, Q)) {
    (qp(a), qp(b))
}

/// An interval object (`blackbox=True`).
struct Boxed<T>(T);

impl Py2 for Boxed<RealInterval> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(Bound::new(py, PyRealInterval(self.0))?.into_any())
    }
}

impl Py2 for Boxed<ComplexInterval> {
    fn py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(Bound::new(py, PyComplexInterval(self.0))?.into_any())
    }
}

/// `RealInterval`: an isolating interval of a real root.
#[pyclass(
    frozen,
    name = "RealInterval",
    module = "sympy_bela._sympy_bela.polys.rootisolation"
)]
pub struct PyRealInterval(RealInterval);

/// A real or complex interval object (`CRootOf._get_interval()`).
pub fn interval_object<'py>(py: Python<'py>, i: ri::RootInterval) -> PyResult<Bound<'py, PyAny>> {
    match i {
        ri::RootInterval::Real(r) => Boxed(r).py(py),
        ri::RootInterval::Complex(c) => Boxed(c).py(py),
    }
}

/// The interval of either class, for `is_disjoint`.
fn either_interval(o: &Bound<'_, PyAny>) -> PyResult<ri::RootInterval> {
    if let Ok(r) = o.cast::<PyRealInterval>() {
        return Ok(ri::RootInterval::Real(r.get().0.clone()));
    }
    Ok(ri::RootInterval::Complex(
        o.cast::<PyComplexInterval>()?.get().0.clone(),
    ))
}

/// `item in interval`: `(re, im)`.
fn contains(item: &Bound<'_, PyAny>) -> PyResult<ri::Point> {
    Ok(point(Some(item))?.expect("not None"))
}

#[pymethods]
impl PyRealInterval {
    /// `i.func(*i.args)`: `args` holds the interval itself (SymPy's are
    /// its internal state).
    #[new]
    fn new(other: &Bound<'_, PyRealInterval>) -> PyRealInterval {
        PyRealInterval(other.get().0.clone())
    }

    #[getter]
    fn args(slf: Bound<'_, Self>) -> (Bound<'_, Self>,) {
        (slf,)
    }

    #[getter]
    fn func<'py>(slf: &Bound<'py, Self>) -> Bound<'py, pyo3::types::PyType> {
        slf.get_type()
    }

    fn as_tuple(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(q2(self.0.as_tuple()).py(py)?.unbind())
    }

    /// `ZZ`: SymPy clears the denominators before it isolates real roots, so
    /// a polynomial over `QQ` has intervals over `ZZ` too.
    #[getter]
    fn dom<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        static ZZ: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        ZZ.import(py, DOMAINS, "ZZ").cloned()
    }

    #[getter]
    fn max_denom(&self) -> num_bigint::BigInt {
        self.0.max_denom()
    }

    fn is_disjoint(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.0.is_disjoint(&either_interval(other)?))
    }

    fn __contains__(&self, item: &Bound<'_, PyAny>) -> PyResult<bool> {
        let (re, im) = contains(item)?;
        Ok(self.0.contains(&re, &im))
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .cast::<PyRealInterval>()
            .is_ok_and(|o| o.get().0 == self.0)
    }

    #[getter]
    fn a(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.a()).py(py)?.unbind())
    }

    #[getter]
    fn b(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.b()).py(py)?.unbind())
    }

    #[getter]
    fn dx(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.dx()).py(py)?.unbind())
    }

    #[getter]
    fn center(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.center()).py(py)?.unbind())
    }

    fn refine(&self) -> PyRealInterval {
        PyRealInterval(self.0.refine())
    }

    fn refine_size(&self, dx: &Bound<'_, PyAny>) -> PyResult<PyRealInterval> {
        Ok(PyRealInterval(self.0.refine_size(&rat1(dx)?)))
    }

    fn refine_step(&self, steps: usize) -> PyRealInterval {
        PyRealInterval(self.0.refine_step(steps))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!(
            "RealInterval({})",
            self.as_tuple(py)?.bind(py).str()?
        ))
    }
}

/// `ComplexInterval`: an isolating rectangle of a complex root.
#[pyclass(
    frozen,
    name = "ComplexInterval",
    module = "sympy_bela._sympy_bela.polys.rootisolation"
)]
pub struct PyComplexInterval(ComplexInterval);

#[pymethods]
impl PyComplexInterval {
    /// `i.func(*i.args)`: `args` holds the interval itself (SymPy's are
    /// its internal state).
    #[new]
    fn new(other: &Bound<'_, PyComplexInterval>) -> PyComplexInterval {
        PyComplexInterval(other.get().0.clone())
    }

    #[getter]
    fn args(slf: Bound<'_, Self>) -> (Bound<'_, Self>,) {
        (slf,)
    }

    #[getter]
    fn func<'py>(slf: &Bound<'py, Self>) -> Bound<'py, pyo3::types::PyType> {
        slf.get_type()
    }

    /// `QQ`: SymPy bisects rectangles in the field of fractions.
    #[getter]
    fn dom<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        static QQ: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        QQ.import(py, DOMAINS, "QQ").cloned()
    }

    fn as_tuple(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(rect(self.0.as_tuple()).py(py)?.unbind())
    }

    #[getter]
    fn ax(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.ax()).py(py)?.unbind())
    }

    #[getter]
    fn ay(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.ay()).py(py)?.unbind())
    }

    #[getter]
    fn bx(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.bx()).py(py)?.unbind())
    }

    #[getter]
    fn by(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.by()).py(py)?.unbind())
    }

    #[getter]
    fn conj(&self) -> bool {
        self.0.conj()
    }

    #[getter]
    fn max_denom(&self) -> num_bigint::BigInt {
        self.0.max_denom()
    }

    fn is_disjoint(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(self.0.is_disjoint(&either_interval(other)?))
    }

    fn __contains__(&self, item: &Bound<'_, PyAny>) -> PyResult<bool> {
        let (re, im) = contains(item)?;
        Ok(self.0.contains(&re, &im))
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .cast::<PyComplexInterval>()
            .is_ok_and(|o| o.get().0 == self.0)
    }

    #[getter]
    fn a(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(qp(self.0.a().clone()).py(py)?.unbind())
    }

    #[getter]
    fn b(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(qp(self.0.b().clone()).py(py)?.unbind())
    }

    #[getter]
    fn dx(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.dx()).py(py)?.unbind())
    }

    #[getter]
    fn dy(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Q(self.0.dy()).py(py)?.unbind())
    }

    #[getter]
    fn center(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(qp(self.0.center()).py(py)?.unbind())
    }

    fn conjugate(&self) -> PyComplexInterval {
        PyComplexInterval(self.0.conjugate())
    }

    fn refine(&self) -> PyResult<PyComplexInterval> {
        Ok(PyComplexInterval(self.0.refine().map_err(perr)?))
    }

    fn refine_step(&self, steps: usize) -> PyResult<PyComplexInterval> {
        Ok(PyComplexInterval(self.0.refine_step(steps).map_err(perr)?))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!(
            "ComplexInterval({})",
            self.as_tuple(py)?.bind(py).str()?
        ))
    }
}

/// The real roots' intervals, or (`blackbox`) interval objects.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyRealInterval>()?;
    m.add_class::<PyComplexInterval>()?;
    crate::native::add_functions(
        m,
        &[
            "dup_sturm",
            "dup_root_upper_bound",
            "dup_root_lower_bound",
            "dup_cauchy_upper_bound",
            "dup_cauchy_lower_bound",
            "dup_mignotte_sep_bound_squared",
            "dup_step_refine_real_root",
            "dup_inner_refine_real_root",
            "dup_outer_refine_real_root",
            "dup_inner_isolate_real_roots",
            "dup_inner_isolate_positive_roots",
            "dup_inner_isolate_negative_roots",
            "dup_refine_real_root",
            "dup_isolate_real_roots_sqf",
            "dup_isolate_real_roots",
            "dup_isolate_real_roots_list",
            "dup_count_real_roots",
            "dup_count_complex_roots",
            "dup_isolate_complex_roots_sqf",
            "dup_isolate_all_roots_sqf",
            "dup_isolate_all_roots",
        ],
    )?;
    Ok(())
}
