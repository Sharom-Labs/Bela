//! `ANP`: the Python class of the shared algebraic-polynomial value
//! (`bela_native::ops::polys::anp`). Its named methods are table
//! operations; this file holds the constructor, the properties, Python's
//! slots and `unify` (whose result carries a Python callable).

use std::sync::Arc;

use bela_native::ops::polys::anp::{AnpValue, dup_arg, operand};
use bela_polys::densebasic as db;
use bela_polys::domain::{Coef, Dom};
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::native::{to_value, value_to_py, with_ctx};
use crate::polys::conv::{Py2, coef_in, dom_of, dom_to_py};

type Obj<'py> = Bound<'py, PyAny>;

/// An algebraic number (SymPy's `ANP`).
#[pyclass(
    frozen,
    name = "ANP",
    module = "sympy_bela._sympy_bela.polys.polyclasses"
)]
#[derive(Clone)]
pub struct PyANP {
    pub inner: Arc<AnpValue>,
}

fn list<'py>(py: Python<'py>, f: &[Coef], k: &Dom) -> PyResult<Obj<'py>> {
    let _out = crate::polys::conv::with_out_dom(k);
    f.to_vec().py(py)
}

/// The representation and modulus over `QQ` of a standalone `ANP` (over
/// `ZZ` or `QQ`): it stands for the element of the algebraic field with
/// that modulus.
pub fn qq_parts(
    obj: &Obj<'_>,
) -> Option<(
    Vec<num_rational::BigRational>,
    Vec<num_rational::BigRational>,
)> {
    let a = obj.cast::<PyANP>().ok()?;
    let a = &a.get().inner;
    if !matches!(a.dom, Dom::QQ | Dom::ZZ) {
        return None;
    }
    let q = |f: &[Coef]| -> Vec<num_rational::BigRational> {
        db::dup_convert(f, &a.dom, &Dom::QQ)
            .into_iter()
            .map(|c| match c {
                Coef::Rat(r) => r,
                _ => unreachable!("a rational"),
            })
            .collect()
    };
    Some((q(&a.rep), q(&a.modulus)))
}

impl PyANP {
    pub fn wrap(value: AnpValue) -> Self {
        PyANP {
            inner: Arc::new(value),
        }
    }

    /// `g` as the element it unifies with: an `ANP` or a field element.
    fn other(&self, py: Python<'_>, g: &Obj<'_>) -> PyResult<Arc<AnpValue>> {
        let g = to_value(g)?;
        with_ctx(py, |ctx| operand(ctx, &self.inner, &g))
    }

    /// `f op g` of an `ANP` or a ground operand; NotImplemented otherwise.
    fn ground_or_anp<'py>(
        &self,
        py: Python<'py>,
        g: &Obj<'py>,
        anp: fn(&AnpValue, &AnpValue) -> bela_native::Result<AnpValue>,
        ground: fn(&AnpValue, &Coef) -> bela_native::Result<AnpValue>,
    ) -> PyResult<Obj<'py>> {
        let f = &self.inner;
        let result = if let Ok(g) = g.cast::<PyANP>() {
            anp(f, &g.get().inner)
        } else {
            match coef_in(g, &f.dom) {
                Ok(c) => ground(f, &c),
                Err(_) => return Ok(py.NotImplemented().into_bound(py)),
            }
        };
        let value = result.map_err(|e| crate::native::error(py, e))?;
        PyANP::wrap(value).into_bound_py_any(py)
    }
}

#[pymethods]
impl PyANP {
    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(slf.as_any(), name, None))
    }

    #[new]
    fn py_new(py: Python<'_>, rep: &Obj<'_>, r#mod: &Obj<'_>, dom: &Obj<'_>) -> PyResult<Self> {
        let k = dom_of(dom)?;
        let (rep, modulus) = (to_value(rep)?, to_value(r#mod)?);
        let value = with_ctx(py, |ctx| {
            let rep = dup_arg(ctx, &rep, &k, true)?;
            let modulus = dup_arg(ctx, &modulus, &k, false)?;
            AnpValue::reduced(rep, modulus, k.clone())
        })?;
        Ok(PyANP::wrap(value))
    }

    #[getter]
    fn dom<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        dom_to_py(py, &self.inner.dom)
    }

    #[getter]
    fn rep<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        list(py, &self.inner.rep, &self.inner.dom)
    }

    #[getter]
    fn r#mod<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        value_to_py(py, self.inner.modulus_values(), None)
    }

    #[getter]
    fn is_zero(&self) -> bool {
        self.inner.is_zero()
    }

    #[getter]
    fn is_one(&self) -> bool {
        self.inner.is_one()
    }

    #[getter]
    fn is_ground(&self) -> bool {
        self.inner.is_ground()
    }

    /// `(ANP, (a.to_list(), a.mod_to_list(), a.dom))`, as SymPy's.
    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        let py = slf.py();
        let a = slf.get();
        let args = (a.rep(py)?, a.r#mod(py)?, a.dom(py)?).into_pyobject(py)?;
        PyTuple::new(py, [slf.get_type().into_any(), args.into_any()])
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!(
            "ANP({}, {}, {})",
            self.rep(py)?.str()?,
            self.r#mod(py)?.str()?,
            self.dom(py)?.str()?
        ))
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        // Equal ANPs can carry different views of the same modulus.
        let modulus = list(py, &self.inner.modulus, &self.inner.dom)?;
        format!(
            "ANP({}, {}, {})",
            self.rep(py)?.str()?,
            modulus.str()?,
            self.dom(py)?.str()?
        )
        .into_bound_py_any(py)?
        .hash()
    }

    /// `f.unify(g)`: `(dom, per, F, G, mod)`.
    fn unify<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        let g = self.other(py, g)?;
        let (f, g) = self
            .inner
            .unify(&g)
            .map_err(|e| crate::native::error(py, e))?;
        let proto = f.clone();
        let per = pyo3::types::PyCFunction::new_closure(py, None, None, move |args, _| {
            let py = args.py();
            let rep = to_value(&args.get_item(0)?)?;
            let rep = with_ctx(py, |ctx| dup_arg(ctx, &rep, &proto.dom, true))?;
            Ok::<_, PyErr>(PyANP::wrap(proto.per(rep)))
        })?;
        let items = vec![
            dom_to_py(py, &f.dom)?,
            per.into_any(),
            list(py, &f.rep, &f.dom)?,
            list(py, &g.rep, &g.dom)?,
            value_to_py(py, f.modulus_values(), None)?,
        ];
        Ok(PyTuple::new(py, items)?.into_any())
    }

    fn __bool__(&self) -> bool {
        !self.inner.is_zero()
    }

    fn __richcmp__<'py>(
        &self,
        py: Python<'py>,
        g: &Obj<'py>,
        op: pyo3::basic::CompareOp,
    ) -> PyResult<Obj<'py>> {
        use pyo3::basic::CompareOp::{Eq, Ne};
        let Ok(g) = self.other(py, g) else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        let Ok((f, g)) = self.inner.unify(&g) else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        match op {
            Eq => (f.rep == g.rep).into_bound_py_any(py),
            Ne => (f.rep != g.rep).into_bound_py_any(py),
            _ => Ok(py.NotImplemented().into_bound(py)),
        }
    }

    fn __neg__(&self) -> Self {
        PyANP::wrap(self.inner.neg())
    }

    fn __pos__(&self) -> Self {
        self.clone()
    }

    fn __add__<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.ground_or_anp(py, g, AnpValue::add, |f, c| Ok(f.add_ground(c)))
    }

    fn __radd__<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.__add__(py, g)
    }

    fn __sub__<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.ground_or_anp(py, g, AnpValue::sub, |f, c| Ok(f.sub_ground(c)))
    }

    fn __rsub__<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.__neg__().__add__(py, g)
    }

    fn __mul__<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.ground_or_anp(py, g, AnpValue::mul, |f, c| Ok(f.mul_ground(c)))
    }

    fn __rmul__<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.__mul__(py, g)
    }

    fn __truediv__<'py>(&self, py: Python<'py>, g: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.ground_or_anp(py, g, AnpValue::exquo, AnpValue::quo_ground)
    }

    fn __pow__(slf: &Bound<'_, Self>, n: &Obj<'_>, _m: &Obj<'_>) -> PyResult<Py<PyAny>> {
        slf.call_method1("pow", (n,)).map(Bound::unbind)
    }

    fn __divmod__(slf: &Bound<'_, Self>, g: &Obj<'_>) -> PyResult<Py<PyAny>> {
        slf.call_method1("div", (g,)).map(Bound::unbind)
    }

    fn __mod__(slf: &Bound<'_, Self>, g: &Obj<'_>) -> PyResult<Py<PyAny>> {
        slf.call_method1("rem", (g,)).map(Bound::unbind)
    }
}
