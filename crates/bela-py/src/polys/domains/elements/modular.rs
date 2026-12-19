//! `ModularInteger` (`sympy/polys/domains/modularinteger.py`): the elements
//! of `GF(p)`.

use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed as _, Zero as _};
use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use bela_polys::domain::{Coef, Dom};
use bela_polys::ff::FFDom;

use super::super::convert;
use super::super::errors::{int_zero_division, poly_error};
use bela_ntheory::util::PowMod as _;

/// The residues' `a % b` as Python ints: a zero `b` raises Python's own
/// `ZeroDivisionError`.
fn int_mod(py: Python<'_>, a: &BigInt, b: &BigInt) -> PyResult<BigInt> {
    if b.is_zero() {
        return Err(int_zero_division(py, a, "rem"));
    }
    Ok(a.mod_floor(b))
}

/// An element of `GF(p)`: a residue `val` in `[0, p)`.
#[pyclass(
    frozen,
    name = "ModularInteger",
    module = "sympy_bela.polys.domains.modularinteger"
)]
pub struct ModInt {
    pub(crate) val: BigInt,
    pub(crate) ff: Arc<FFDom>,
}

impl ModInt {
    pub(crate) fn wrap(py: Python<'_>, val: BigInt, ff: Arc<FFDom>) -> PyResult<Bound<'_, PyAny>> {
        Ok(Bound::new(py, ModInt { val, ff })?.into_any())
    }

    #[allow(clippy::new_ret_no_self, clippy::wrong_self_convention)]
    fn new(&self, py: Python<'_>, v: BigInt) -> PyResult<Py<PyAny>> {
        let val = self.ff.reduce(&v);
        Ok(Self::wrap(py, val, self.ff.clone())?.unbind())
    }

    /// `_get_val(other)`: the residue of another element of this field or
    /// of anything `ZZ` converts; `None` otherwise.
    fn get_val(&self, other: &Bound<'_, PyAny>) -> Option<BigInt> {
        if let Ok(m) = other.cast::<ModInt>() {
            let m = m.get();
            return (m.ff.p == self.ff.p).then(|| m.val.clone());
        }
        match convert::convert(other, &Dom::ZZ) {
            Ok(Coef::Int(n)) => Some(n),
            _ => None,
        }
    }

    fn binop(
        &self,
        other: &Bound<'_, PyAny>,
        f: impl FnOnce(&BigInt) -> PyResult<BigInt>,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        match self.get_val(other) {
            Some(v) => {
                let r = f(&v)?;
                self.new(py, r)
            }
            None => Ok(py.NotImplemented()),
        }
    }

    fn invert_val(&self, v: &BigInt) -> PyResult<BigInt> {
        self.ff.inv(v).map_err(poly_error)
    }

    fn name(&self) -> String {
        let p = &self.ff.p;
        if self.ff.sym {
            format!("SymmetricModularIntegerMod{p}")
        } else {
            format!("ModularIntegerMod{p}")
        }
    }
}

#[pymethods]
impl ModInt {
    #[getter]
    fn val(&self) -> BigInt {
        self.val.clone()
    }

    #[getter]
    fn r#mod(&self) -> BigInt {
        self.ff.p.clone()
    }

    #[getter]
    fn sym(&self) -> bool {
        self.ff.sym
    }

    fn __repr__(&self) -> String {
        format!("{}({})", self.name(), self.val)
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.new(py, -&self.val)
    }

    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(&self.val + v))
    }

    fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(v + &self.val))
    }

    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(&self.val - v))
    }

    fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(v - &self.val))
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(&self.val * v))
    }

    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(v * &self.val))
    }

    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(&self.val * self.invert_val(v)?))
    }

    fn __rtruediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| Ok(v * self.invert_val(&self.val)?))
    }

    fn __mod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| int_mod(other.py(), &self.val, v))
    }

    fn __rmod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |v| int_mod(other.py(), v, &self.val))
    }

    fn __pow__(
        &self,
        py: Python<'_>,
        exp: &Bound<'_, PyAny>,
        _modulo: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let e: BigInt = exp.call_method0("__int__")?.extract()?;
        if e.is_zero() {
            return self.new(py, BigInt::from(1));
        }
        let (v, e) = if e.is_negative() {
            (self.invert_val(&self.val)?, -e)
        } else {
            (self.val.clone(), e)
        };
        self.new(py, v.pow_mod(&e, &self.ff.p))
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Some(v) = self.get_val(other) else {
            return Ok(py.NotImplemented());
        };
        let v = v.mod_floor(&self.ff.p);
        if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
            // Under FLINT ground types SymPy's prime fields use FLINT's
            // `nmod`, which has no ordering.
            if self.ff.is_field() && crate::external::flint_ground_types(py) {
                return Ok(py.NotImplemented());
            }
            deprecated_compare(py)?;
        }
        let r = match op {
            CompareOp::Eq => self.val == v,
            CompareOp::Ne => self.val != v,
            CompareOp::Lt => self.val < v,
            CompareOp::Le => self.val <= v,
            CompareOp::Gt => self.val > v,
            CompareOp::Ge => self.val >= v,
        };
        Ok(pyo3::types::PyBool::new(py, r)
            .to_owned()
            .into_any()
            .unbind())
    }

    fn __reduce__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let k = super::super::wrap_dom(py, Dom::FF(self.ff.clone()))?;
        let builtins = py.import("builtins")?;
        let _ = builtins;
        (k.getattr("__call__")?, (self.val.clone(),))
            .into_pyobject(py)
            .map(|t| t.into_any())
    }
}

/// The warning SymPy gives for ordering comparisons of `ModularInteger`s.
fn deprecated_compare(py: Python<'_>) -> PyResult<()> {
    let warn = py
        .import("sympy_bela.utilities.exceptions")?
        .getattr("sympy_deprecation_warning")?;
    let kw = pyo3::types::PyDict::new(py);
    kw.set_item("deprecated_since_version", "1.13")?;
    kw.set_item("active_deprecations_target", "modularinteger-compare")?;
    kw.set_item("stacklevel", 2)?;
    warn.call(
        ("Ordering of ModularInteger is deprecated. Use the integer value instead.",),
        Some(&kw),
    )?;
    Ok(())
}
