//! Thin conversion and public surface for native indexed expressions.
pub(crate) mod array;
pub(crate) mod array_expr;
pub(crate) mod tens;
use crate::attr::AttrExt as _;
use crate::{Out, require};
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::types::{PyList, PySet, PyTuple};
use bela_core::indexed as ix;
use bela_core::{Expr, Node};
pyo3::create_exception!(_sympy_bela, IndexException, PyException);
pyo3::create_exception!(_sympy_bela, IndexConformanceException, PyException);
/// The tensor exception of class `class` (`bela_native::core_exception`).
pub(crate) fn error_of(class: &str, msg: String) -> PyErr {
    match class {
        "IndexConformanceException" => IndexConformanceException::new_err(msg),
        _ => IndexException::new_err(msg),
    }
}
fn convert(a: &Bound<'_, PyAny>) -> PyResult<Expr> {
    require(
        &a.py()
            .import("sympy_bela.core.sympify")?
            .getattr("sympify")?
            .call1((a,))?,
    )
}
// Only Python set-hash transport remains at this boundary.
#[pyfunction]
fn _index_order(indices: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let values = indices
        .try_iter()?
        .map(|v| require(&v?))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(set_order(indices.py(), values)?
        .into_iter()
        .map(Out)
        .collect())
}
#[doc = bela_docs::sympy__tensor__index_methods__get_contraction_structure!()]
#[pyfunction]
fn _get_contraction_structure<'py>(
    py: Python<'py>,
    expr: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let order = wrap_pyfunction!(_index_order, py)?;
    let args = PyTuple::new(py, [expr.clone(), order.into_any()])?;
    crate::native::call(py, "_slim_te1_contraction_structure", &args, None)
        .map(|v| v.into_bound(py))
}
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    array::register(m)?;
    array_expr::register(m)?;
    tens::register(m)?;
    ix::register_array_protocol(Box::new(UserArrayProtocol));
    m.add("IndexException", m.py().get_type::<IndexException>())?;
    m.add(
        "IndexConformanceException",
        m.py().get_type::<IndexConformanceException>(),
    )?;
    m.add_function(wrap_pyfunction!(_get_contraction_structure, m)?)?;
    Ok(())
}

/// Private keys reproduce SymPy's set iteration at the interop boundary.
/// This does not alter bela's global expression hash/equality/order.
#[pyclass(frozen)]
struct IndexKey {
    e: Expr,
    hash: isize,
}
#[pymethods]
impl IndexKey {
    fn __hash__(&self) -> isize {
        self.hash
    }
    fn __eq__(&self, other: &Self) -> bool {
        self.e == other.e
    }
}
fn reference_hash(py: Python<'_>, e: &Expr) -> PyResult<isize> {
    if ix::is_null(e) {
        return py.None().bind(py).hash();
    }
    if let Node::Number(_) = e.node() {
        return Out(e.clone()).into_pyobject(py)?.hash();
    }
    let mut parts = vec![
        bela_core::order::class_name(e)
            .into_pyobject(py)?
            .into_any()
            .unbind(),
    ];
    if let Node::Symbol(s) = e.node() {
        parts.push(s.name().into_pyobject(py)?.into_any().unbind());
        let mut facts = s.assumptions().to_vec();
        facts.sort_by_key(|(f, _)| f.name());
        for (f, b) in facts {
            parts.push((f.name(), b).into_pyobject(py)?.into_any().unbind());
        }
    } else {
        for a in bela_core::order::sympy_args(e) {
            parts.push(
                Bound::new(
                    py,
                    IndexKey {
                        e: a.clone(),
                        hash: reference_hash(py, &a)?,
                    },
                )?
                .into_any()
                .unbind(),
            );
        }
    }
    PyTuple::new(py, parts)?.hash()
}
pub(crate) fn set_order(py: Python<'_>, indices: Vec<Expr>) -> PyResult<Vec<Expr>> {
    let keys = indices
        .into_iter()
        .map(|e| {
            Ok(IndexKey {
                hash: reference_hash(py, &e)?,
                e,
            })
        })
        .collect::<PyResult<Vec<_>>>()?;
    let s = PySet::new(py, keys)?;
    s.iter()
        .map(|k| Ok(k.extract::<PyRef<'_, IndexKey>>()?.e.clone()))
        .collect()
}

struct UserArrayProtocol;
impl ix::ArrayProtocol for UserArrayProtocol {
    fn has_getitem(&self, e: &Expr) -> bool {
        let result =
            crate::host_attach(|py| Out(e.clone()).into_pyobject(py)?.has_attr("__getitem__"));
        match result {
            Ok(v) => v,
            Err(e) => {
                crate::stash(e);
                true
            }
        }
    }
    fn iterable(&self, e: &Expr) -> bool {
        let result = crate::host_attach(|py| {
            Out(e.clone())
                .into_pyobject(py)?
                .is_instance(&py.import("collections.abc")?.getattr("Iterable")?)
        });
        match result {
            Ok(v) => v,
            Err(e) => {
                crate::stash(e);
                false
            }
        }
    }
    fn getitem(&self, e: &Expr, indices: &[Expr]) -> Option<Expr> {
        let result = crate::host_attach(|py| {
            let obj = Out(e.clone()).into_pyobject(py)?;
            let r = if indices.len() == 1 {
                obj.get_item(Out(indices[0].clone()))?
            } else {
                obj.get_item(PyList::new(py, indices.iter().cloned().map(Out))?)?
            };
            convert(&r)
        });
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                crate::stash(e);
                None
            }
        }
    }
}
