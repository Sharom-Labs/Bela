//! `PythonMPQ` (`sympy/external/pythonmpq.py`): the elements of `QQ` with
//! SymPy's pure-Python ground types, a reduced fraction with a positive
//! denominator.

use bela_ntheory::util::PowMod as _;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{Signed as _, ToPrimitive as _, Zero as _};
use pyo3::basic::CompareOp;
use pyo3::exceptions::PyZeroDivisionError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyFloat, PyInt, PyTuple, PyType};

/// A rational number `numerator/denominator` in lowest terms.
#[pyclass(
    frozen,
    name = "PythonMPQ",
    module = "sympy_bela.polys.domains.pythonrational"
)]
pub struct Mpq {
    pub(crate) q: BigRational,
    pub(crate) source: bela_polys::pythonrational::Metadata,
    // SymPy stores these Python ints directly. Recreating them on every
    // property read costs more than the arithmetic for small fractions.
    // Exact ints cannot form cycles or retain a Python class.
    numerator: PyOnceLock<Py<PyInt>>,
    denominator: PyOnceLock<Py<PyInt>>,
}

impl Clone for Mpq {
    fn clone(&self) -> Self {
        Self::from_source(self.q.clone(), self.source)
    }
}

impl Mpq {
    pub fn new(q: BigRational) -> Mpq {
        Self::from_source(q, Default::default())
    }
    pub(crate) fn from_source(q: BigRational, source: bela_polys::pythonrational::Metadata) -> Mpq {
        Mpq {
            q,
            source,
            numerator: PyOnceLock::new(),
            denominator: PyOnceLock::new(),
        }
    }
}

/// `p/q` checked for a zero divisor, as `_new_check`.
fn checked(p: BigInt, q: BigInt) -> PyResult<Mpq> {
    if q.is_zero() {
        return Err(PyZeroDivisionError::new_err(format!(
            "Zero divisor {p}/{q}"
        )));
    }
    Ok(Mpq::new(BigRational::new(p, q)))
}

/// A value PythonMPQ operates with: another PythonMPQ or an int.
fn operand(o: &Bound<'_, PyAny>) -> Option<BigRational> {
    if let Ok(m) = o.cast::<Mpq>() {
        return Some(m.get().q.clone());
    }
    if o.is_instance_of::<PyInt>() {
        return o.extract::<BigInt>().ok().map(BigRational::from_integer);
    }
    None
}

/// A value PythonMPQ compares with: also anything with integer
/// `numerator` and `denominator` (`Fraction`, another library's mpq).
fn comparand(o: &Bound<'_, PyAny>) -> Option<BigRational> {
    if let Some(q) = operand(o) {
        return Some(q);
    }
    if o.is_instance_of::<PyFloat>() {
        return None;
    }
    let n = o.getattr("numerator").ok()?.extract::<BigInt>().ok()?;
    let d = o.getattr("denominator").ok()?.extract::<BigInt>().ok()?;
    if d.is_zero() {
        return None;
    }
    Some(BigRational::new(n, d))
}

const HASH_MODULUS: i64 = (1 << 61) - 1;
const HASH_INF: i64 = 314159;

/// Python's hash of a rational, as `Fraction.__hash__`.
pub(crate) fn rational_hash(q: &BigRational) -> i64 {
    let m = BigInt::from(HASH_MODULUS);
    let d = q.denom().mod_floor(&m);
    let h = if d.is_zero() {
        HASH_INF
    } else {
        // `pow(d, -1, M)`: M is prime.
        let dinv = d.pow_mod(&(&m - 2), &m);
        let n = q.numer().abs().mod_floor(&m);
        (n * dinv).mod_floor(&m).to_i64().expect("below 2**61")
    };
    let r = if q.numer().is_negative() { -h } else { h };
    if r == -1 { -2 } else { r }
}

/// `int(q)`: truncated towards zero.
pub(crate) fn trunc(q: &BigRational) -> BigInt {
    let (p, d) = (q.numer(), q.denom());
    if p.is_negative() {
        -((-p).div_floor(d))
    } else {
        p.div_floor(d)
    }
}

#[pymethods]
impl Mpq {
    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(slf.as_any(), name, None))
    }

    #[new]
    #[classmethod]
    #[pyo3(signature = (*args, **kwargs), text_signature = "(numerator, denominator=None)")]
    fn py_new(
        cls: &Bound<'_, PyType>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        let py = cls.py();
        let values: Vec<_> = std::iter::once(cls.as_any().clone())
            .chain(args.iter())
            .collect();
        let positional = PyTuple::new(py, values)?;
        let result = crate::native::call(py, "PythonMPQ.__new__", &positional, kwargs)?;
        Ok(result.bind(py).extract::<PyRef<'_, Self>>()?.clone())
    }

    #[getter]
    fn numerator<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyInt>> {
        self.numerator
            .get_or_try_init(py, || match self.source.boolean_numerator {
                Some(value) => Ok(value
                    .into_pyobject(py)?
                    .to_owned()
                    .into_any()
                    .cast_into::<PyInt>()?
                    .unbind()),
                None => self.q.numer().clone().into_pyobject(py).map(Bound::unbind),
            })
            .map(|value| value.bind(py).clone())
    }

    #[getter]
    fn denominator<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyInt>> {
        self.denominator
            .get_or_try_init(py, || {
                self.q.denom().clone().into_pyobject(py).map(Bound::unbind)
            })
            .map(|value| value.bind(py).clone())
    }

    fn __int__(&self) -> BigInt {
        trunc(&self.q)
    }

    /// `sympify(q)`: the `Rational`.
    fn _sympy_(&self) -> crate::Out {
        crate::Out(crate::polys::domains::convert::to_sympy(
            &bela_polys::domain::Coef::Rat(self.q.clone()),
            &bela_polys::domain::Dom::QQ,
        ))
    }

    /// The three methods that SageMath looks for in an object that it is to
    /// turn into a rational number, a real number, or a real interval.
    /// Without them, `QQ(q)`, and the roots of a polynomial that SageMath
    /// takes from `CRootOf`, end with an error.
    fn _rational_<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let rationals = py
            .import(pyo3::intern!(py, "sage.all"))?
            .getattr(pyo3::intern!(py, "QQ"))?;
        rationals
            .call1((self.numerator(py)?,))?
            .div(rationals.call1((self.denominator(py)?,))?)
    }

    fn _mpfr_<'py>(&self, field: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        field.call1((self._rational_(field.py())?,))
    }

    fn _real_mpfi_<'py>(&self, field: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        field.call1((self._rational_(field.py())?,))
    }

    fn __float__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let n = self.q.numer().clone().into_pyobject(py)?;
        n.call_method1("__truediv__", (self.q.denom().clone(),))
    }

    fn __bool__(&self) -> bool {
        !self.q.is_zero()
    }

    fn __hash__(&self) -> i64 {
        rational_hash(&self.q)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        let q = slf.get();
        (
            slf.get_type(),
            (q.numerator(slf.py())?, q.denominator(slf.py())?),
        )
            .into_pyobject(slf.py())
    }

    fn __str__(&self) -> String {
        self.source.str(&self.q)
    }

    fn __repr__(&self) -> String {
        self.source.repr(&self.q)
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyObject_ {
        let py = other.py();
        let Some(o) = comparand(other) else {
            return py.NotImplemented();
        };
        let r = match op {
            CompareOp::Eq => self.q == o,
            CompareOp::Ne => self.q != o,
            CompareOp::Lt => self.q < o,
            CompareOp::Le => self.q <= o,
            CompareOp::Gt => self.q > o,
            CompareOp::Ge => self.q >= o,
        };
        r.into_pyobject(py)
            .map(|b| b.to_owned().into_any().unbind())
            .unwrap_or_else(|_| py.None())
    }

    fn __abs__(&self) -> Mpq {
        Mpq::new(self.q.abs())
    }

    fn __pos__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __neg__(&self) -> Mpq {
        Mpq::new(-&self.q)
    }

    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyObject_ {
        binop(other, |o| Ok(Mpq::new(&self.q + o)))
    }

    fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyObject_ {
        binop(other, |o| Ok(Mpq::new(o + &self.q)))
    }

    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyObject_ {
        binop(other, |o| Ok(Mpq::new(&self.q - o)))
    }

    fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyObject_ {
        binop(other, |o| Ok(Mpq::new(o - &self.q)))
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyObject_ {
        binop(other, |o| Ok(Mpq::new(&self.q * o)))
    }

    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyObject_ {
        binop(other, |o| Ok(Mpq::new(o * &self.q)))
    }

    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        binop_err(other, |o| {
            if o.is_zero() {
                return Err(super::errors::mpq_zero_division(other.py(), self.q.numer()));
            }
            Ok(Mpq::new(&self.q / o))
        })
    }

    fn __rtruediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        binop_err(other, |o| {
            if self.q.is_zero() {
                return Err(super::errors::mpq_zero_division(other.py(), o.numer()));
            }
            Ok(Mpq::new(o / &self.q))
        })
    }

    fn __pow__(&self, exp: &Bound<'_, PyAny>, _modulo: &Bound<'_, PyAny>) -> PyResult<Mpq> {
        let e: BigInt = exp.extract()?;
        let (mut p, mut q) = (self.q.numer().clone(), self.q.denom().clone());
        let mut e = e;
        if e.is_negative() {
            std::mem::swap(&mut p, &mut q);
            e = -e;
        }
        let e = e
            .to_u32()
            .ok_or_else(|| pyo3::exceptions::PyOverflowError::new_err("exponent too large"))?;
        checked(
            num_traits::pow(p, e as usize),
            num_traits::pow(q, e as usize),
        )
    }
}

type PyObject_ = Py<PyAny>;

fn binop(other: &Bound<'_, PyAny>, f: impl FnOnce(&BigRational) -> PyResult<Mpq>) -> PyObject_ {
    let py = other.py();
    match operand(other) {
        Some(o) => match f(&o).and_then(|m| Ok(Bound::new(py, m)?.into_any().unbind())) {
            Ok(v) => v,
            Err(_) => py.NotImplemented(),
        },
        None => py.NotImplemented(),
    }
}

fn binop_err(
    other: &Bound<'_, PyAny>,
    f: impl FnOnce(&BigRational) -> PyResult<Mpq>,
) -> PyResult<Py<PyAny>> {
    let py = other.py();
    match operand(other) {
        Some(o) => Ok(Bound::new(py, f(&o)?)?.into_any().unbind()),
        None => Ok(py.NotImplemented()),
    }
}
