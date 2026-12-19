//! `ExpressionDomain.Expression`
//! (`sympy/polys/domains/expressiondomain.py`): an element of `EX`, an
//! expression kept simplified by the domain's arithmetic.
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use bela_core::Expr;
use bela_polys::domain::{Coef, Dom};

use super::super::errors::poly_error;
use crate::{Out, PyExpr, ctx, require};

#[pyclass(
    frozen,
    name = "Expression",
    module = "sympy_bela.polys.domains.expressiondomain"
)]
pub struct Expression {
    pub(crate) ex: Expr,
}

impl Expression {
    pub(crate) fn new(ex: Expr) -> Expression {
        Expression { ex }
    }

    fn dom() -> Dom {
        ctx().domain_ex()
    }

    fn coef(&self) -> Coef {
        Coef::Ex(ctx().expr_ex_elem(self.ex.clone()))
    }

    fn of_coef(py: Python<'_>, c: &Coef) -> PyResult<Py<PyAny>> {
        match c {
            Coef::Ex(e) => Ok(Bound::new(py, Expression::new(ctx().ex_elem_expr(e)))?
                .into_any()
                .unbind()),
            _ => unreachable!("an EX element"),
        }
    }

    /// `f._to_ex(g)`: another `Expression`, or `None` when `g` doesn't
    /// sympify.
    /// `Expression(ex)`.
    pub(crate) fn of_obj(ex: &Bound<'_, PyAny>) -> PyResult<Self> {
        Self::py_new(ex)
    }

    fn to_ex(g: &Bound<'_, PyAny>) -> Option<Expr> {
        if let Ok(e) = g.cast::<Expression>() {
            return Some(e.get().ex.clone());
        }
        if let Ok(e) = g.cast::<PyExpr>() {
            return Some(e.get().inner.clone());
        }
        if let Ok(e) = require(g) {
            return Some(e);
        }
        let s = g
            .py()
            .import("sympy_bela.sympy")
            .ok()?
            .getattr("sympify")
            .ok()?;
        let e = s.call1((g,)).ok()?;
        e.cast::<PyExpr>().ok().map(|e| e.get().inner.clone())
    }

    fn binop(
        &self,
        other: &Bound<'_, PyAny>,
        f: impl FnOnce(&Dom, &Coef, &Coef) -> PyResult<Coef>,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        match Self::to_ex(other) {
            Some(o) => {
                let o = Coef::Ex(ctx().expr_ex_elem(o));
                Self::of_coef(py, &f(&Self::dom(), &self.coef(), &o)?)
            }
            None => Ok(py.NotImplemented()),
        }
    }
}

#[pymethods]
impl Expression {
    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(slf.as_any(), name, None))
    }

    #[new]
    fn py_new(ex: &Bound<'_, PyAny>) -> PyResult<Self> {
        match Self::to_ex(ex) {
            Some(e) => Ok(Expression::new(e)),
            None => Err(pyo3::exceptions::PyTypeError::new_err(format!(
                "cannot sympify {}",
                super::super::convert::py_str(ex)
            ))),
        }
    }

    #[getter]
    fn ex(&self) -> Out {
        Out(self.ex.clone())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!(
            "EX({})",
            Out(self.ex.clone()).into_pyobject(py)?.repr()?
        ))
    }

    fn __str__(&self) -> String {
        format!("EX({})", bela_core::display::to_str(&self.ex))
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        ("Expression", Out(self.ex.clone()))
            .into_pyobject(py)?
            .hash()
    }

    fn as_expr(&self) -> Out {
        Out(self.ex.clone())
    }

    fn numer(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Self::of_coef(py, &Self::dom().numer(&self.coef()))
    }

    fn denom(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Self::of_coef(py, &Self::dom().denom(&self.coef()))
    }

    fn simplify(&self, py: Python<'_>, ex: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let e = require(ex)?;
        let d = Self::dom();
        // `cancel(ex).expand(mul=True, deep=False)`: the domain's product
        // with one simplifies.
        let c = d.mul(&Coef::Ex(ctx().expr_ex_elem(e)), &d.one());
        Self::of_coef(py, &c)
    }

    fn parent<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        super::super::wrap_dom(py, Self::dom())
    }

    fn __abs__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Self::of_coef(py, &Self::dom().abs(&self.coef()))
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Self::of_coef(py, &Self::dom().neg(&self.coef()))
    }

    fn __pos__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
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

    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| d.exquo(a, b).map_err(poly_error))
    }

    fn __rtruediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| d.exquo(b, a).map_err(poly_error))
    }

    fn __pow__(
        &self,
        py: Python<'_>,
        n: &Bound<'_, PyAny>,
        _modulo: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let Some(e) = Self::to_ex(n) else {
            return Ok(py.NotImplemented());
        };
        let c = ctx();
        let d = Self::dom();
        if let Ok(k) = n.extract::<usize>() {
            return Self::of_coef(py, &d.pow(&self.coef(), k));
        }
        let p = c.pow(&self.ex, &e).map_err(crate::err)?;
        let r = d.mul(&Coef::Ex(c.expr_ex_elem(p)), &d.one());
        Self::of_coef(py, &r)
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Some(o) = Self::to_ex(other) else {
            return Ok(py.NotImplemented());
        };
        let d = Self::dom();
        let oc = Coef::Ex(ctx().expr_ex_elem(o.clone()));
        let r = match op {
            CompareOp::Eq => self.ex == o,
            CompareOp::Ne => self.ex != o,
            CompareOp::Lt => d.lt(&self.coef(), &oc),
            CompareOp::Gt => d.lt(&oc, &self.coef()),
            CompareOp::Le => !d.lt(&oc, &self.coef()),
            CompareOp::Ge => !d.lt(&self.coef(), &oc),
        };
        Ok(pyo3::types::PyBool::new(py, r)
            .to_owned()
            .into_any()
            .unbind())
    }

    fn __bool__(&self) -> bool {
        !self.ex.is_zero()
    }

    fn gcd(&self, py: Python<'_>, _other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        Self::of_coef(py, &Self::dom().one())
    }

    fn lcm(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.lcm(a, b)))
    }
}
