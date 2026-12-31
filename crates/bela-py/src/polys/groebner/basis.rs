//! The Python object of a Groebner basis value: SymPy's `GroebnerBasis`
//! is the `Basic` shell `sympy_bela.polys._groebner.GroebnerBasis` over this
//! state (the basis of `bela_native::GroebnerValue`). `groebner` and the
//! methods `fglm`, `reduce`, `contains` are the shared table's
//! (`bela_native::ops::polys::groebner`); this holds the Python
//! protocols (items, equality, hashing) and the attributes.
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::{Arc, OnceLock};

use bela_core::Expr;
use bela_native::GroebnerValue;
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

use crate::polys::conv::dom_to_py;
use crate::polys::orderings::order_obj;
use crate::{Out, ctx, pp};

type Obj<'py> = Bound<'py, PyAny>;
type Poly = bela_polytools::poly::Poly;

/// The native state of a Groebner basis.
#[pyclass(
    frozen,
    name = "_GroebnerBasis",
    module = "sympy_bela._sympy_bela.polys.polytools"
)]
pub struct PyGroebnerBasis {
    pub(crate) v: Arc<GroebnerValue>,
    /// The expressions of the basis, built when first asked for: `G[i]` and
    /// `G.exprs[i]` in a loop would build all of them each time.
    exprs: OnceLock<Vec<Expr>>,
}

/// The Python `Poly` of a poly.
fn poly_obj<'py>(py: Python<'py>, p: Poly) -> PyResult<Obj<'py>> {
    py.import("sympy_bela.polys")?
        .getattr("Poly")?
        .call_method1("_new", (pp(p),))
}

/// The `GroebnerBasis` object of a value.
pub(crate) fn to_py<'py>(py: Python<'py>, v: Arc<GroebnerValue>) -> PyResult<Obj<'py>> {
    let state = Bound::new(
        py,
        PyGroebnerBasis {
            v,
            exprs: OnceLock::new(),
        },
    )?;
    py.import("sympy_bela.polys._groebner")?
        .getattr("GroebnerBasis")?
        .call_method1("_new", (state,))
}

/// The basis of a Python `GroebnerBasis` (or its state).
pub(crate) fn of_py(o: &Obj<'_>) -> PyResult<Option<Arc<GroebnerValue>>> {
    if let Ok(s) = o.cast::<PyGroebnerBasis>() {
        return Ok(Some(s.get().v.clone()));
    }
    let cls = o
        .py()
        .import("sympy_bela.polys._groebner")?
        .getattr("GroebnerBasis")?;
    if !o.is_instance(&cls)? {
        return Ok(None);
    }
    let s = o.call_method0("_state")?;
    Ok(Some(s.cast::<PyGroebnerBasis>()?.get().v.clone()))
}

impl PyGroebnerBasis {
    /// The items: `Poly`s with the option `polys`, or else expressions.
    fn items<'py>(&self, py: Python<'py>) -> PyResult<Vec<Obj<'py>>> {
        if self.v.polys {
            self.polys_vec(py)
        } else {
            self.exprs_vec(py)
        }
    }

    fn exprs_vec<'py>(&self, py: Python<'py>) -> PyResult<Vec<Obj<'py>>> {
        let basis = &self.v.g.basis;
        self.exprs
            .get_or_init(|| basis.iter().map(|p| ctx().poly_as_expr(p)).collect())
            .iter()
            .map(|e| Out(e.clone()).into_bound_py_any(py))
            .collect()
    }

    fn polys_vec<'py>(&self, py: Python<'py>) -> PyResult<Vec<Obj<'py>>> {
        self.v
            .g
            .basis
            .iter()
            .map(|p| poly_obj(py, p.clone()))
            .collect()
    }
}

#[pymethods]
impl PyGroebnerBasis {
    #[getter]
    fn exprs<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.exprs_vec(py)?.into_bound_py_any(py)
    }

    #[getter]
    fn polys<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.polys_vec(py)?.into_bound_py_any(py)
    }

    #[getter]
    fn gens<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.v.g.gens.iter().cloned().map(Out))
    }

    #[getter]
    fn domain<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        dom_to_py(py, &self.v.g.dom)
    }

    #[getter]
    fn order<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        order_obj(py, self.v.g.order)
    }

    /// Whether the basis items are `Poly`s (SymPy's `polys` option).
    #[getter]
    fn _polys(&self) -> bool {
        self.v.polys
    }

    #[getter]
    fn is_zero_dimensional(&self) -> bool {
        self.v.g.is_zero_dimensional()
    }

    fn __len__(&self) -> usize {
        self.v.g.basis.len()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        Ok(PyList::new(py, self.items(py)?)?.try_iter()?.into_any())
    }

    fn __getitem__<'py>(&self, py: Python<'py>, item: &Obj<'py>) -> PyResult<Obj<'py>> {
        PyList::new(py, self.items(py)?)?.as_any().get_item(item)
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        let key = (
            PyTuple::new(py, self.exprs_vec(py)?)?,
            self.v.g.order.name(),
        );
        key.into_bound_py_any(py)?.hash()
    }

    fn __eq__<'py>(&self, py: Python<'py>, other: &Obj<'py>) -> PyResult<bool> {
        if let Ok(o) = other.cast::<PyGroebnerBasis>() {
            let o = &o.get().v;
            return Ok(self.v.g.basis == o.g.basis
                && self.v.g.order == o.g.order
                && self.v.polys == o.polys);
        }
        if other.cast::<PyList>().is_err() && other.cast::<PyTuple>().is_err() {
            return Ok(false);
        }
        let other = PyList::new(py, other.try_iter()?.collect::<PyResult<Vec<_>>>()?)?;
        let exprs = PyList::new(py, self.exprs_vec(py)?)?;
        if exprs.as_any().eq(&other)? {
            return Ok(true);
        }
        PyList::new(py, self.polys_vec(py)?)?.as_any().eq(&other)
    }

    fn __ne__<'py>(&self, py: Python<'py>, other: &Obj<'py>) -> PyResult<bool> {
        Ok(!self.__eq__(py, other)?)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyGroebnerBasis>()?;
    crate::native::add_functions(m, &["groebner"])
}
