//! How the traversals see a tree: a node's operator, its children,
//! whether it is a leaf, and how to rebuild it (`sympy.strategies.util`'s
//! `basic_fns` and `expr_fns`).
//!
//! A `fns` mapping may hold any callables. The ones `basic_fns` and
//! `expr_fns` hold are recognised and run here without calling back.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple, PyType};

static BASIC: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static BASIC_NEW: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static NEW: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static EXPR_NEW: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static LEAF: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static CHILDREN: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// `sympy_bela.core.Basic`, imported on first use.
pub(crate) fn basic(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    BASIC.import(py, "sympy_bela.core", "Basic")
}

/// `Basic.__new__(cls, *args)`: a node of class `cls` built without
/// evaluation.
pub(crate) fn basic_new<'py>(
    cls: &Bound<'py, PyAny>,
    args: impl IntoIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let new = BASIC_NEW.get_or_try_init(py, || basic(py)?.getattr("__new__").map(Bound::unbind))?;
    new.bind(py).call1(with_head(cls, args)?)
}

/// The tuple `(head, *args)`.
fn with_head<'py>(
    head: &Bound<'py, PyAny>,
    args: impl IntoIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyTuple>> {
    let mut all = vec![head.clone()];
    all.extend(args);
    PyTuple::new(head.py(), all)
}

// `new(cls, *args)`: `Basic.__new__`, the rebuild of `basic_fns`.
#[doc = ""]
#[pyfunction]
#[pyo3(signature = (cls, *args))]
fn new<'py>(cls: &Bound<'py, PyAny>, args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
    basic_new(cls, args.iter())
}

/// `op(*args)`: the rebuild of `expr_fns`, through the constructor.
#[pyfunction]
#[pyo3(signature = (op, *args))]
fn expr_new<'py>(
    op: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    op.call1(args)
}

/// Whether `x` is a leaf: not a `Basic`, or an atom.
#[pyfunction]
pub(crate) fn leaf(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(!x.is_instance(basic(x.py())?)? || x.getattr("is_Atom")?.is_truthy()?)
}

/// `x.args`.
#[pyfunction]
fn children<'py>(x: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    x.getattr("args")
}

fn func<'py>(
    cell: &'static PyOnceLock<Py<PyAny>>,
    py: Python<'py>,
    f: impl FnOnce(Python<'py>) -> PyResult<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    cell.get_or_try_init(py, || f(py).map(Bound::unbind))
        .map(|f| f.bind(py).clone())
}

fn fns_dict<'py>(py: Python<'py>, new_fn: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("op", py.get_type::<PyType>())?;
    d.set_item("new", new_fn)?;
    d.set_item(
        "leaf",
        func(&LEAF, py, |py| Ok(wrap_pyfunction!(leaf, py)?.into_any()))?,
    )?;
    d.set_item(
        "children",
        func(&CHILDREN, py, |py| {
            Ok(wrap_pyfunction!(children, py)?.into_any())
        })?,
    )?;
    Ok(d)
}

/// A node's rebuild.
pub(crate) enum New {
    /// `Basic.__new__(op, *args)`.
    Basic,
    /// `op(*args)`.
    Call,
    Py(Py<PyAny>),
}

/// The tree access of a traversal; `None` is the `basic_fns` behaviour.
pub(crate) struct Fns {
    op: Option<Py<PyAny>>,
    new: New,
    leaf: Option<Py<PyAny>>,
    children: Option<Py<PyAny>>,
}

impl Fns {
    /// Read a `fns` mapping (default `basic_fns`).
    pub(crate) fn from_py(fns: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let Some(fns) = fns else {
            return Ok(Fns {
                op: None,
                new: New::Basic,
                leaf: None,
                children: None,
            });
        };
        let py = fns.py();
        let get = |k: &str| fns.call_method1("get", (k,));
        let builtin = |v: &Bound<'_, PyAny>, cell: &PyOnceLock<Py<PyAny>>| {
            cell.get(py).is_some_and(|f| v.is(f))
        };
        let op = get("op")?;
        let new = get("new")?;
        let leaf = get("leaf")?;
        let children = get("children")?;
        Ok(Fns {
            op: (!op.is(py.get_type::<PyType>())).then(|| op.unbind()),
            new: if builtin(&new, &NEW) {
                New::Basic
            } else if builtin(&new, &EXPR_NEW) {
                New::Call
            } else {
                New::Py(new.unbind())
            },
            leaf: (!builtin(&leaf, &LEAF)).then(|| leaf.unbind()),
            children: (!builtin(&children, &CHILDREN)).then(|| children.unbind()),
        })
    }

    pub(crate) fn clone_ref(&self, py: Python<'_>) -> Self {
        let c = |f: &Option<Py<PyAny>>| f.as_ref().map(|f| f.clone_ref(py));
        Fns {
            op: c(&self.op),
            new: match &self.new {
                New::Basic => New::Basic,
                New::Call => New::Call,
                New::Py(f) => New::Py(f.clone_ref(py)),
            },
            leaf: c(&self.leaf),
            children: c(&self.children),
        }
    }

    pub(crate) fn is_leaf(&self, x: &Bound<'_, PyAny>) -> PyResult<bool> {
        match &self.leaf {
            None => leaf(x),
            Some(f) => f.bind(x.py()).call1((x,))?.is_truthy(),
        }
    }

    pub(crate) fn children<'py>(&self, x: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        let c = match &self.children {
            None => x.getattr("args")?,
            Some(f) => f.bind(x.py()).call1((x,))?,
        };
        c.try_iter()?.collect()
    }

    pub(crate) fn op<'py>(&self, x: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        match &self.op {
            None => Ok(x.get_type().into_any()),
            Some(f) => f.bind(x.py()).call1((x,)),
        }
    }

    pub(crate) fn rebuild<'py>(
        &self,
        op: &Bound<'py, PyAny>,
        args: Vec<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = op.py();
        match &self.new {
            New::Basic => basic_new(op, args),
            New::Call => op.call1(PyTuple::new(py, args)?),
            New::Py(f) => f.bind(py).call1(with_head(op, args)?),
        }
    }
}

pub fn register_util(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let new_fn = func(&NEW, py, |_| Ok(wrap_pyfunction!(new, m)?.into_any()))?;
    let expr_new_fn = func(&EXPR_NEW, py, |py| {
        Ok(wrap_pyfunction!(expr_new, py)?.into_any())
    })?;
    m.add("new", &new_fn)?;
    m.add("basic_fns", fns_dict(py, new_fn)?)?;
    m.add("expr_fns", fns_dict(py, expr_new_fn)?)?;
    Ok(())
}
