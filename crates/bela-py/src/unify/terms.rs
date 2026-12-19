//! The unifier's own terms (`sympy.unify.core`): `Compound`, an operator
//! applied to args, and the wild tokens `Variable` and `CondVariable`.

use crate::native::convert::retained_value as raw;
use pyo3::prelude::*;
use bela_native::ops::terms_policy as policy;

fn fields(py: Python<'_>, values: &[&Py<PyAny>]) -> Vec<bela_native::Value> {
    values.iter().map(|value| raw(value.bind(py))).collect()
}
fn equal_fields(
    slf: &Bound<'_, PyAny>,
    other: &Bound<'_, PyAny>,
    left: &[&Py<PyAny>],
    right: &[&Py<PyAny>],
) -> PyResult<bool> {
    let py = slf.py();
    crate::native::with_ctx(py, |c| {
        policy::equal(
            c,
            &raw(&slf.get_type().into_any()),
            &raw(&other.get_type().into_any()),
            &fields(py, left),
            &fields(py, right),
        )
    })
}
fn hash_of(slf: &Bound<'_, PyAny>, parts: &[&Py<PyAny>]) -> PyResult<isize> {
    crate::native::with_ctx(slf.py(), |c| {
        policy::hash(
            c,
            &raw(&slf.get_type().into_any()),
            &fields(slf.py(), parts),
        )
    })
    .map(|value| value as isize)
}
fn string(py: Python<'_>, kind: &str, parts: &[&Py<PyAny>]) -> PyResult<String> {
    crate::native::with_ctx(py, |c| policy::string(c, kind, &fields(py, parts)))
}

/// An interior node: an operator and a tuple of args.
#[pyclass(frozen, subclass, module = "sympy_bela.unify.core")]
pub struct Compound {
    #[pyo3(get)]
    pub(crate) op: Py<PyAny>,
    #[pyo3(get)]
    pub(crate) args: Py<PyAny>,
}

#[pymethods]
impl Compound {
    #[new]
    pub(crate) fn new(op: Py<PyAny>, args: Py<PyAny>) -> Self {
        Compound { op, args }
    }

    fn __eq__(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let a = slf.get();
        let b = other.cast::<Compound>().ok().map(|value| value.get());
        let right = b.map(|b| vec![&b.op, &b.args]).unwrap_or_default();
        equal_fields(slf.as_any(), other, &[&a.op, &a.args], &right)
    }

    fn __ne__(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(!Self::__eq__(slf, other)?)
    }

    fn __hash__(slf: &Bound<'_, Self>) -> PyResult<isize> {
        let c = slf.get();
        hash_of(slf.as_any(), &[&c.op, &c.args])
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        string(py, "Compound", &[&self.op, &self.args])
    }
}

/// A wild token.
#[pyclass(frozen, subclass, module = "sympy_bela.unify.core")]
pub struct Variable {
    #[pyo3(get)]
    pub(crate) arg: Py<PyAny>,
}

/// Do two `Variable`s (of the same type) wrap equal args?
pub(crate) fn variables_eq(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    let (Ok(x), Ok(y)) = (a.cast::<Variable>(), b.cast::<Variable>()) else {
        return Ok(None);
    };
    equal_fields(a, b, &[&x.get().arg], &[&y.get().arg]).map(Some)
}

#[pymethods]
impl Variable {
    #[new]
    pub(crate) fn new(arg: Py<PyAny>) -> Self {
        Variable { arg }
    }

    fn __eq__(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(variables_eq(slf.as_any(), other)?.unwrap_or(false))
    }

    fn __ne__(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(!Self::__eq__(slf, other)?)
    }

    fn __hash__(slf: &Bound<'_, Self>) -> PyResult<isize> {
        hash_of(slf.as_any(), &[&slf.get().arg])
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        string(py, "Variable", &[&self.arg])
    }
}

/// A wild token that matches only where `valid(match)` holds.
#[pyclass(frozen, subclass, module = "sympy_bela.unify.core")]
pub struct CondVariable {
    #[pyo3(get)]
    pub(crate) arg: Py<PyAny>,
    #[pyo3(get)]
    pub(crate) valid: Py<PyAny>,
}

#[pymethods]
impl CondVariable {
    #[new]
    fn new(arg: Py<PyAny>, valid: Py<PyAny>) -> Self {
        CondVariable { arg, valid }
    }

    fn __eq__(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let a = slf.get();
        let b = other.cast::<CondVariable>().ok().map(|value| value.get());
        let right = b.map(|b| vec![&b.arg, &b.valid]).unwrap_or_default();
        equal_fields(slf.as_any(), other, &[&a.arg, &a.valid], &right)
    }

    fn __ne__(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(!Self::__eq__(slf, other)?)
    }

    fn __hash__(slf: &Bound<'_, Self>) -> PyResult<isize> {
        let c = slf.get();
        hash_of(slf.as_any(), &[&c.arg, &c.valid])
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        string(py, "CondVariable", &[&self.arg])
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Compound>()?;
    m.add_class::<Variable>()?;
    m.add_class::<CondVariable>()?;
    for name in ["Compound", "Variable", "CondVariable"] {
        let key = format!("sympy.unify.core.{name}");
        if let Some(spec) = bela_native::object::class::spec(&key) {
            crate::native::classes::capture(m.getattr(name)?.cast()?, spec)?;
        }
    }
    Ok(())
}
