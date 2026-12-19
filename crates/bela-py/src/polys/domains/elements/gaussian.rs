//! `GaussianInteger` and `GaussianRational`
//! (`sympy/polys/domains/gaussiandomains.py`): the elements `x + y*I` of
//! `ZZ_I` and `QQ_I`.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed as _, Zero as _};
use pyo3::basic::CompareOp;
use pyo3::exceptions::PyZeroDivisionError;
use pyo3::prelude::*;
use bela_polys::domain::{Coef, Dom};
use bela_polys::gauss as gs;

use super::super::convert;
use super::super::mpq::Mpq;

/// A Gaussian element; `field` tells `QQ_I` from `ZZ_I`.
#[pyclass(
    frozen,
    subclass,
    name = "GaussianElement",
    module = "sympy_bela.polys.domains.gaussiandomains"
)]
pub struct Gaussian {
    pub(crate) x: BigRational,
    pub(crate) y: BigRational,
    pub(crate) field: bool,
}

#[pyclass(frozen, extends = Gaussian, name = "GaussianInteger", module = "sympy_bela.polys.domains.gaussiandomains")]
pub struct GaussianInteger;

#[pyclass(frozen, extends = Gaussian, name = "GaussianRational", module = "sympy_bela.polys.domains.gaussiandomains")]
pub struct GaussianRational;

fn part<'py>(py: Python<'py>, v: &BigRational, field: bool) -> PyResult<Bound<'py, PyAny>> {
    Ok(if field {
        Bound::new(py, Mpq::new(v.clone()))?.into_any()
    } else {
        v.to_integer().into_pyobject(py)?.into_any()
    })
}

impl Gaussian {
    pub(crate) fn wrap(
        py: Python<'_>,
        x: BigRational,
        y: BigRational,
        field: bool,
    ) -> PyResult<Bound<'_, PyAny>> {
        let base = Gaussian { x, y, field };
        if field {
            Ok(Bound::new(
                py,
                PyClassInitializer::from(base).add_subclass(GaussianRational),
            )?
            .into_any())
        } else {
            Ok(Bound::new(
                py,
                PyClassInitializer::from(base).add_subclass(GaussianInteger),
            )?
            .into_any())
        }
    }

    fn dom(&self) -> Dom {
        if self.field { Dom::QQ_I } else { Dom::ZZ_I }
    }

    fn coef(&self) -> Coef {
        if self.field {
            Coef::GRat(Box::new((self.x.clone(), self.y.clone())))
        } else {
            Coef::GInt(Box::new((self.x.to_integer(), self.y.to_integer())))
        }
    }

    fn of_coef(py: Python<'_>, c: &Coef) -> PyResult<Py<PyAny>> {
        let d = match c {
            Coef::GRat(_) => Dom::QQ_I,
            _ => Dom::ZZ_I,
        };
        Ok(convert::to_py(py, c, &d)?.unbind())
    }

    /// `_get_xy(other)`: `other` in this element's domain, if it converts.
    fn other(&self, other: &Bound<'_, PyAny>) -> Option<Coef> {
        convert::convert(other, &self.dom()).ok()
    }

    fn binop(
        &self,
        other: &Bound<'_, PyAny>,
        f: impl FnOnce(&Dom, &Coef, &Coef) -> PyResult<Coef>,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        match self.other(other) {
            Some(o) => {
                let d = self.dom();
                Self::of_coef(py, &f(&d, &self.coef(), &o)?)
            }
            None => Ok(py.NotImplemented()),
        }
    }

    fn to_qq_i(&self) -> Coef {
        Coef::GRat(Box::new((self.x.clone(), self.y.clone())))
    }

    /// `divmod(self, other)` with `other` in this domain.
    fn divmod_coef(&self, o: &Coef) -> PyResult<(Coef, Coef)> {
        let d = self.dom();
        if o.is_zero() {
            // `GaussianInteger.__divmod__` and `GaussianRational.__divmod__`.
            let s = self.str_();
            return Err(PyZeroDivisionError::new_err(if self.field {
                format!("{s} % 0")
            } else {
                format!("divmod({s}, 0)")
            }));
        }
        if self.field {
            let q = d
                .exquo(&self.coef(), o)
                .map_err(super::super::errors::poly_error)?;
            return Ok((q, d.zero()));
        }
        let (Coef::GInt(a), Coef::GInt(b)) = (self.coef(), o.clone()) else {
            unreachable!("Gaussian integers")
        };
        let (q, r) = gs::gi_divmod(&a, &b);
        Ok((Coef::GInt(Box::new(q)), Coef::GInt(Box::new(r))))
    }

    fn str_(&self) -> String {
        let e = convert::to_sympy(&self.coef(), &self.dom());
        bela_core::display::to_str(&e)
    }
}

#[pymethods]
impl Gaussian {
    /// `cls.new(x, y)`: the element `x + y*I` of the class's domain.
    #[classmethod]
    fn new<'py>(
        cls: &Bound<'py, pyo3::types::PyType>,
        x: &Bound<'py, PyAny>,
        y: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        cls.call1((x, y))
    }

    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(slf.as_any(), name, None))
    }

    #[getter]
    fn x<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        part(py, &self.x, self.field)
    }

    #[getter]
    fn y<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        part(py, &self.y, self.field)
    }

    /// `_get_xy(other)`: the parts of `other` in this domain, or
    /// `(None, None)`.
    fn _get_xy<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        match self.other(other) {
            Some(Coef::GInt(g)) => (g.0.clone(), g.1.clone())
                .into_pyobject(py)
                .map(|t| t.into_any()),
            Some(Coef::GRat(g)) => (part(py, &g.0, true)?, part(py, &g.1, true)?)
                .into_pyobject(py)
                .map(|t| t.into_any()),
            _ => (py.None(), py.None())
                .into_pyobject(py)
                .map(|t| t.into_any()),
        }
    }

    fn __richcmp__(
        slf: PyRef<'_, Self>,
        other: &Bound<'_, PyAny>,
        op: CompareOp,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        if matches!(op, CompareOp::Le | CompareOp::Ge) {
            let name = if matches!(op, CompareOp::Le) {
                "GaussianElement.__le__"
            } else {
                "GaussianElement.__ge__"
            };
            let args =
                pyo3::types::PyTuple::new(py, [slf.into_pyobject(py)?.into_any(), other.clone()])?;
            return crate::native::call(py, name, &args, None);
        }
        let Ok(o) = other.cast::<Gaussian>() else {
            return Ok(py.NotImplemented());
        };
        let o = o.get();
        let r = match op {
            CompareOp::Eq | CompareOp::Ne => {
                if o.field != slf.field {
                    return Ok(py.NotImplemented());
                }
                let eq = slf.x == o.x && slf.y == o.y;
                if matches!(op, CompareOp::Eq) { eq } else { !eq }
            }
            // `[y, x] < [y', x']`
            CompareOp::Lt => (&slf.y, &slf.x) < (&o.y, &o.x),
            CompareOp::Gt => (&slf.y, &slf.x) > (&o.y, &o.x),
            CompareOp::Le | CompareOp::Ge => unreachable!("shared object ordering slots above"),
        };
        Ok(pyo3::types::PyBool::new(py, r)
            .to_owned()
            .into_any()
            .unbind())
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Gaussian::wrap(py, -&self.x, -&self.y, self.field)?.unbind())
    }

    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.add(a, b)))
    }

    fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.add(b, a)))
    }

    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.sub(a, b)))
    }

    fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.sub(b, a)))
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.mul(a, b)))
    }

    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.mul(b, a)))
    }

    fn __pow__(
        &self,
        py: Python<'_>,
        exp: &Bound<'_, PyAny>,
        _modulo: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let e: BigInt = exp.extract()?;
        let mut base = self.coef();
        let mut d = self.dom();
        if e.is_zero() {
            return Self::of_coef(py, &d.one());
        }
        if e.is_negative() {
            d = Dom::QQ_I;
            base = d
                .exquo(&d.one(), &self.to_qq_i())
                .map_err(|_| PyZeroDivisionError::new_err("1 / 0"))?;
        }
        let n: usize = e
            .abs()
            .try_into()
            .map_err(|_| pyo3::exceptions::PyOverflowError::new_err("exponent too large"))?;
        Self::of_coef(py, &d.pow(&base, n))
    }

    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Ok(o) = convert::convert(other, &Dom::QQ_I) else {
            return Ok(py.NotImplemented());
        };
        if o.is_zero() {
            return Err(PyZeroDivisionError::new_err(format!("{} / 0", self.str_())));
        }
        let q = Dom::QQ_I
            .exquo(&self.to_qq_i(), &o)
            .map_err(super::super::errors::poly_error)?;
        Self::of_coef(py, &q)
    }

    fn __rtruediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Ok(o) = convert::convert(other, &Dom::QQ_I) else {
            return Ok(py.NotImplemented());
        };
        if self.x.is_zero() && self.y.is_zero() {
            return Err(PyZeroDivisionError::new_err(format!(
                "{} / 0",
                convert::py_str(other)
            )));
        }
        let q = Dom::QQ_I
            .exquo(&o, &self.to_qq_i())
            .map_err(super::super::errors::poly_error)?;
        Self::of_coef(py, &q)
    }

    fn __divmod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Some(o) = self.other(other) else {
            return Ok(py.NotImplemented());
        };
        let (q, r) = self.divmod_coef(&o)?;
        Ok((Self::of_coef(py, &q)?, Self::of_coef(py, &r)?)
            .into_pyobject(py)?
            .into_any()
            .unbind())
    }

    fn __rdivmod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Some(o) = self.other(other) else {
            return Ok(py.NotImplemented());
        };
        let lhs = Self::of_coef(py, &o)?;
        lhs.bind(py)
            .call_method1("__divmod__", (self.coef_obj(py)?,))
            .map(|b| b.unbind())
    }

    fn __floordiv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.qr(other, false, 0)
    }

    fn __rfloordiv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.qr(other, true, 0)
    }

    fn __mod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.qr(other, false, 1)
    }

    fn __rmod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.qr(other, true, 1)
    }
}

impl Gaussian {
    fn coef_obj(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Self::of_coef(py, &self.coef())
    }

    fn qr(&self, other: &Bound<'_, PyAny>, reflected: bool, i: usize) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let r = if reflected {
            self.__rdivmod__(other)?
        } else {
            self.__divmod__(other)?
        };
        if r.is(py.NotImplemented()) {
            return Ok(r);
        }
        Ok(r.bind(py).get_item(i)?.unbind())
    }
}

#[pymethods]
impl GaussianInteger {
    /// The domain of the parts, `ZZ`.
    #[getter]
    fn base(slf: PyRef<'_, Self>) -> PyResult<Bound<'_, PyAny>> {
        super::super::wrap_dom(slf.py(), Dom::ZZ)
    }

    #[new]
    #[pyo3(signature = (x, y=None), text_signature = "(x, y=0)")]
    fn py_new(
        x: &Bound<'_, PyAny>,
        y: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let conv = |v: &Bound<'_, PyAny>| -> PyResult<BigRational> {
            match convert::convert(v, &Dom::ZZ)? {
                Coef::Int(n) => Ok(BigRational::from_integer(n)),
                _ => unreachable!(),
            }
        };
        let y = match y {
            Some(y) => conv(y)?,
            None => BigRational::zero(),
        };
        Ok(PyClassInitializer::from(Gaussian {
            x: conv(x)?,
            y,
            field: false,
        })
        .add_subclass(GaussianInteger))
    }
}

#[pymethods]
impl GaussianRational {
    /// The domain of the parts, `QQ`.
    #[getter]
    fn base(slf: PyRef<'_, Self>) -> PyResult<Bound<'_, PyAny>> {
        super::super::wrap_dom(slf.py(), Dom::QQ)
    }

    #[new]
    #[pyo3(signature = (x, y=None), text_signature = "(x, y=0)")]
    fn py_new(
        x: &Bound<'_, PyAny>,
        y: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let conv = |v: &Bound<'_, PyAny>| -> PyResult<BigRational> {
            match convert::convert(v, &Dom::QQ)? {
                Coef::Rat(q) => Ok(q),
                _ => unreachable!(),
            }
        };
        let y = match y {
            Some(y) => conv(y)?,
            None => BigRational::zero(),
        };
        Ok(PyClassInitializer::from(Gaussian {
            x: conv(x)?,
            y,
            field: true,
        })
        .add_subclass(GaussianRational))
    }
}
