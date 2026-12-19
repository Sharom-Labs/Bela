//! `sympy.core.exprtools`' `Factors` and `Term` (`bela_core::Factors`
//! and `Context::term_parts`), as Python classes.

use pyo3::basic::CompareOp;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyFrozenSet, PyInt, PyList, PyTuple};
use bela_core::Factors as CoreFactors;

use crate::core::classes;
use crate::{Out, ctx, err, require};

/// SymPy's `Factors`: a product as `{base: exponent}`.
#[pyclass(module = "sympy_bela.core.exprtools", name = "Factors", frozen)]
#[derive(Clone)]
pub(crate) struct Factors {
    pub(crate) inner: CoreFactors,
}

impl Factors {
    pub(crate) fn of(inner: CoreFactors) -> Self {
        Factors { inner }
    }

    /// `Factors(factors)`.
    fn build(factors: Option<&Bound<'_, PyAny>>) -> PyResult<CoreFactors> {
        let c = ctx();
        let Some(f) = factors.filter(|f| !f.is_none()) else {
            return Ok(CoreFactors::default());
        };
        if let Ok(f) = f.cast::<Factors>() {
            return Ok(f.get().inner.clone());
        }
        let py = f.py();
        if f.is_instance_of::<PyInt>() || f.is_instance_of::<PyFloat>() {
            return c
                .factors_of(&crate::core::sympify::sympify_expr(f)?)
                .map_err(err);
        }
        if f.is_instance(&classes::basic(py)?)? {
            return c.factors_of(&require(f)?).map_err(err);
        }
        let Ok(items) = f.call_method0("items") else {
            return Err(PyTypeError::new_err("expecting Expr or dictionary"));
        };
        let mut d = CoreFactors::default();
        for item in items.try_iter()? {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            d.0.push((
                crate::core::sympify::sympify_expr(&k)?,
                crate::core::sympify::sympify_expr(&v)?,
            ));
        }
        c.factors_from_dict(d).map_err(err)
    }

    /// `other` as `Factors`, and whether it was given as something else.
    fn other(other: &Bound<'_, PyAny>) -> PyResult<(CoreFactors, bool)> {
        match other.cast::<Factors>() {
            Ok(f) => Ok((f.get().inner.clone(), false)),
            Err(_) => Ok((Self::build(Some(other))?, true)),
        }
    }
}

impl Factors {
    fn native(&self, other: &Bound<'_, PyAny>, name: &str) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let object = Py::new(py, self.clone())?.into_bound(py).into_any();
        crate::native::call(py, name, &PyTuple::new(py, [object, other.clone()])?, None)
    }
    fn mul(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(self
            .native(other, "Factors.mul")?
            .bind(other.py())
            .cast::<Self>()?
            .get()
            .clone())
    }
    fn pow(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(self
            .native(other, "Factors.pow")?
            .bind(other.py())
            .cast::<Self>()?
            .get()
            .clone())
    }
    fn div<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
        self.native(other, "Factors.div")?
            .into_bound(other.py())
            .cast_into::<PyTuple>()
            .map_err(Into::into)
    }
    fn quo(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.native(other, "Factors.quo")
    }
    fn rem(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.native(other, "Factors.rem")
    }
}

#[pymethods]
impl Factors {
    #[new]
    #[pyo3(signature = (factors=None))]
    fn new(factors: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self::of(Self::build(factors)?))
    }

    /// The dict `{base: exponent}`.
    #[getter]
    fn factors<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for (k, v) in &self.inner.0 {
            d.set_item(Out(k.clone()), Out(v.clone()))?;
        }
        Ok(d)
    }

    /// The bases.
    #[getter]
    fn gens<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyFrozenSet>> {
        PyFrozenSet::new(py, self.inner.0.iter().map(|(k, _)| Out(k.clone())))
    }

    #[getter]
    fn is_zero(&self) -> bool {
        self.inner.is_zero()
    }

    #[getter]
    fn is_one(&self) -> bool {
        self.inner.is_one()
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        self.mul(other)
    }

    fn __divmod__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
        self.div(other)
    }

    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.quo(other)
    }

    fn __mod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.rem(other)
    }

    fn __pow__(
        &self,
        other: &Bound<'_, PyAny>,
        _modulo: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        self.pow(other)
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let eq = || -> PyResult<bool> { Ok(Self::other(other)?.0 == self.inner) };
        Ok(match op {
            CompareOp::Eq => eq()?.into_pyobject(py)?.to_owned().into_any().unbind(),
            CompareOp::Ne => (!eq()?).into_pyobject(py)?.to_owned().into_any().unbind(),
            _ => py.NotImplemented(),
        })
    }

    /// SymPy's hashes a list, so a `Factors` is unhashable.
    fn __hash__(&self) -> PyResult<isize> {
        Err(PyTypeError::new_err("unhashable type: 'list'"))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let items = PyList::new(
            py,
            self.inner
                .0
                .iter()
                .map(|(k, v)| (Out(k.clone()), Out(v.clone()))),
        )?;
        let ordered = py
            .import("sympy_bela.core.sorting")?
            .getattr("ordered")?
            .call1((items,))?;
        let mut parts = vec![];
        for item in ordered.try_iter()? {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            parts.push(format!("{}: {}", k.str()?, v.str()?));
        }
        Ok(format!("Factors({{{}}})", parts.join(", ")))
    }
}

/// SymPy's `Term`: `coeff*(numer/denom)`, numerator and denominator as
/// `Factors`.
#[pyclass(module = "sympy_bela.core.exprtools", name = "Term", frozen)]
pub(crate) struct Term {
    #[pyo3(get)]
    coeff: Py<PyAny>,
    #[pyo3(get)]
    numer: Py<Factors>,
    #[pyo3(get)]
    denom: Py<Factors>,
}

impl Term {
    fn make(
        py: Python<'_>,
        coeff: Py<PyAny>,
        numer: CoreFactors,
        denom: CoreFactors,
    ) -> PyResult<Self> {
        Ok(Term {
            coeff,
            numer: Py::new(py, Factors::of(numer))?,
            denom: Py::new(py, Factors::of(denom))?,
        })
    }

    fn parts<'py>(&self, py: Python<'py>) -> (Bound<'py, PyAny>, &CoreFactors, &CoreFactors) {
        (
            self.coeff.bind(py).clone(),
            &self.numer.get().inner,
            &self.denom.get().inner,
        )
    }
}

#[pymethods]
impl Term {
    #[new]
    #[pyo3(signature = (term, numer=None, denom=None))]
    fn new(
        term: &Bound<'_, PyAny>,
        numer: Option<Py<Factors>>,
        denom: Option<Py<Factors>>,
    ) -> PyResult<Self> {
        let py = term.py();
        if numer.is_none() && denom.is_none() {
            let e = crate::core::sympify::sympify_expr(term)?;
            if !bela_core::assume::commutes(&e) {
                let cls = py
                    .import("sympy_bela.core.coreerrors")?
                    .getattr("NonCommutativeExpression")?;
                return Err(PyErr::from_value(
                    cls.call1(("commutative expression expected",))?,
                ));
            }
            let (c, n, d) = ctx().term_parts(&e).map_err(err)?;
            return Self::make(py, Out(c).into_pyobject(py)?.unbind(), n, d);
        }
        let empty = || Py::new(py, Factors::of(CoreFactors::default()));
        Ok(Term {
            coeff: term.clone().unbind(),
            numer: match numer {
                Some(n) => n,
                None => empty()?,
            },
            denom: match denom {
                Some(d) => d,
                None => empty()?,
            },
        })
    }

    /// `coeff*(numer/denom)`.
    fn as_expr<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let c = ctx();
        let (coeff, n, d) = self.parts(py);
        let frac = c
            .div(&c.factors_as_expr(n), &c.factors_as_expr(d))
            .map_err(err)?;
        coeff.mul(Out(frac))
    }

    fn mul(&self, py: Python<'_>, other: &Term) -> PyResult<Self> {
        let c = ctx();
        let (sc, sn, sd) = self.parts(py);
        let (oc, on, od) = other.parts(py);
        let coeff = sc.mul(oc)?;
        let numer = c.factors_mul(sn, on).map_err(err)?;
        let denom = c.factors_mul(sd, od).map_err(err)?;
        let (numer, denom) = c.factors_normal(&numer, &denom).map_err(err)?;
        Self::make(py, coeff.unbind(), numer, denom)
    }

    fn inv(&self, py: Python<'_>) -> PyResult<Self> {
        let (coeff, n, d) = self.parts(py);
        let inv = 1i64.into_pyobject(py)?.into_any().div(coeff)?;
        Self::make(py, inv.unbind(), d.clone(), n.clone())
    }

    fn quo(&self, py: Python<'_>, other: &Term) -> PyResult<Self> {
        self.mul(py, &other.inv(py)?)
    }

    fn pow(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        if other.lt(0)? {
            return self.inv(py)?.pow(py, &other.neg()?);
        }
        let (coeff, n, d) = self.parts(py);
        let numer = Factors::of(n.clone()).pow(other)?;
        let denom = Factors::of(d.clone()).pow(other)?;
        Self::make(
            py,
            coeff.pow(other, py.None())?.unbind(),
            numer.inner,
            denom.inner,
        )
    }

    fn gcd(&self, py: Python<'_>, other: &Term) -> PyResult<Self> {
        let c = ctx();
        let (sc, sn, sd) = self.parts(py);
        let (oc, on, od) = other.parts(py);
        let coeff = sc.call_method1("gcd", (oc,))?;
        Self::make(
            py,
            coeff.unbind(),
            c.factors_gcd(sn, on).map_err(err)?,
            c.factors_gcd(sd, od).map_err(err)?,
        )
    }

    fn lcm(&self, py: Python<'_>, other: &Term) -> PyResult<Self> {
        let c = ctx();
        let (sc, sn, sd) = self.parts(py);
        let (oc, on, od) = other.parts(py);
        let coeff = sc.call_method1("lcm", (oc,))?;
        Self::make(
            py,
            coeff.unbind(),
            c.factors_lcm(sn, on).map_err(err)?,
            c.factors_lcm(sd, od).map_err(err)?,
        )
    }

    fn __mul__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match other.cast::<Term>() {
            Ok(o) => Ok(Py::new(py, self.mul(py, o.get())?)?.into_any()),
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    fn __truediv__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        match other.cast::<Term>() {
            Ok(o) => Ok(Py::new(py, self.quo(py, o.get())?)?.into_any()),
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    fn __pow__(
        &self,
        py: Python<'_>,
        other: &Bound<'_, PyAny>,
        _modulo: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        if other.is_instance_of::<PyInt>() {
            Ok(Py::new(py, self.pow(py, other)?)?.into_any())
        } else {
            Ok(py.NotImplemented())
        }
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let eq = || -> PyResult<bool> {
            let o = other.getattr("coeff")?;
            Ok(self.coeff.bind(py).eq(&o)?
                && self.numer.bind(py).eq(other.getattr("numer")?)?
                && self.denom.bind(py).eq(other.getattr("denom")?)?)
        };
        Ok(match op {
            CompareOp::Eq => eq()?.into_pyobject(py)?.to_owned().into_any().unbind(),
            CompareOp::Ne => (!eq()?).into_pyobject(py)?.to_owned().into_any().unbind(),
            _ => py.NotImplemented(),
        })
    }

    /// `hash((coeff, numer, denom))`: unhashable, as a `Factors` is.
    fn __hash__(&self) -> PyResult<isize> {
        Err(PyTypeError::new_err("unhashable type: 'list'"))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!(
            "Term({}, {}, {})",
            self.coeff.bind(py).str()?,
            self.numer.bind(py).repr()?,
            self.denom.bind(py).repr()?
        ))
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Factors>()?;
    m.add_class::<Term>()?;
    Ok(())
}
