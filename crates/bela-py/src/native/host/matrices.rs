//! Python matrix storage, mutation and result-class preservation.

use super::{PyHost, py_err};
use crate::native::convert::to_value;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_core::Context;
use bela_core::matrix_data::Matrix;
use bela_native::{NativeError, Value};

pub(super) fn matrix_dimensions(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<(usize, usize), NativeError> {
    let o = host.obj(v)?;
    if let Some(rep) = dense_rep(&o) {
        let rep = rep.borrow();
        let state = rep.state().map_err(py_err)?;
        return Ok((state.matrix.rows, state.matrix.cols));
    }
    Ok((
        o.getattr(pyo3::intern!(host.py, "rows"))
            .and_then(|v| v.extract())
            .map_err(py_err)?,
        o.getattr(pyo3::intern!(host.py, "cols"))
            .and_then(|v| v.extract())
            .map_err(py_err)?,
    ))
}

pub(super) fn matrix(host: &PyHost<'_>, v: &Value) -> Result<Matrix, NativeError> {
    // An immutable explicit matrix: its entries, read natively.
    if let Value::Expr(e) = v
        && bela_matrices::expressions::is_explicit(e)
    {
        return bela_core::matrix_node::to_matrix(e).map_err(NativeError::Core);
    }
    let o = host.obj(v)?;
    if let Some(rep) = dense_rep(&o) {
        return Ok(rep.borrow().state().map_err(py_err)?.matrix.clone());
    }
    let flat: crate::matrices::dense::Flat<'_> = o
        .call_method0(pyo3::intern!(host.py, "_rs"))
        .and_then(|r| r.extract())
        .map_err(py_err)?;
    crate::matrices::dense::mat(&flat).map_err(py_err)
}

pub(super) fn matrix_is_sparse(host: &PyHost<'_>, v: &Value) -> bool {
    let Ok(o) = host.obj(v) else { return false };
    host.py
        .import("sympy_bela.matrices.sparse")
        .and_then(|m| m.getattr("SparseRepMatrix"))
        .and_then(|c| o.is_instance(&c))
        .unwrap_or(false)
}

pub(super) fn matrix_domain_rep(host: &PyHost<'_>, v: &Value) -> Result<bool, NativeError> {
    host.obj(v)?
        .getattr(pyo3::intern!(host.py, "_dm_rep"))
        .and_then(|d| d.is_truthy())
        .map_err(py_err)
}

pub(super) fn matrix_items(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<bela_native::MatrixItems>, NativeError> {
    let Ok(o) = host.obj(v) else { return Ok(None) };
    // A mutable matrix's native storage, read in place without the
    // `_entry_storage()` call (`MutableRepMatrix._entry_storage` is its
    // `_storage`).
    if let Some(rep) = dense_rep(&o) {
        let rep = rep.borrow();
        let state = rep.state().map_err(py_err)?;
        return Ok(Some(
            state
                .layout
                .items(&state.matrix)
                .map(|(k, e)| (k, e.clone()))
                .collect(),
        ));
    }
    // An immutable matrix keeps its storage state (if any) in its
    // instance dict (`ImmutableRepMatrix._entry_storage`).
    if let Value::Expr(e) = v
        && bela_matrices::expressions::is_explicit(e)
        && let Ok(d) = o.getattr(pyo3::intern!(host.py, "__dict__"))
        && let Ok(d) = d.cast_into::<PyDict>()
        && d.get_item(pyo3::intern!(host.py, "_entry_state"))
            .ok()
            .flatten()
            .is_none()
    {
        return Ok(None);
    }
    let Ok(storage) = o.call_method0(pyo3::intern!(host.py, "_entry_storage")) else {
        return Ok(None);
    };
    if storage.is_none() {
        return Ok(None);
    }
    // The native storage of a mutable matrix: read in place.
    if let Ok(rep) = storage.cast::<crate::matrices::rep::DenseRep>() {
        let rep = rep.borrow();
        let state = rep.state().map_err(py_err)?;
        return Ok(Some(
            state
                .layout
                .items(&state.matrix)
                .map(|(k, e)| (k, e.clone()))
                .collect(),
        ));
    }
    let dok = storage
        .call_method0(pyo3::intern!(host.py, "todok"))
        .and_then(|d| d.cast_into::<PyDict>().map_err(PyErr::from))
        .map_err(py_err)?;
    dok.iter()
        .map(|(k, x)| Ok((k.extract::<(usize, usize)>()?, crate::require(&x)?)))
        .collect::<PyResult<Vec<_>>>()
        .map(Some)
        .map_err(py_err)
}

pub(super) fn matrix_cells(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<(usize, usize, Vec<Value>)>, NativeError> {
    let Ok(o) = host.obj(v) else { return Ok(None) };
    if let Some(rep) = dense_rep(&o) {
        let rep = rep.borrow();
        let state = rep.state().map_err(py_err)?;
        let m = &state.matrix;
        let cells = m.data.iter().cloned().map(Value::Expr).collect();
        return Ok(Some((m.rows, m.cols, cells)));
    }
    let (Ok(rows), Ok(cols), Ok(flat)) = (
        o.getattr(pyo3::intern!(host.py, "rows")),
        o.getattr(pyo3::intern!(host.py, "cols")),
        o.getattr(pyo3::intern!(host.py, "_flat")),
    ) else {
        return Ok(None);
    };
    let cells = flat
        .try_iter()
        .and_then(|it| it.map(|x| to_value(&x?)).collect::<PyResult<Vec<_>>>())
        .map_err(py_err)?;
    Ok(Some((
        rows.extract().map_err(py_err)?,
        cols.extract().map_err(py_err)?,
        cells,
    )))
}

pub(super) fn matrix_setitem(
    host: &PyHost<'_>,
    v: &Value,
    i: usize,
    j: usize,
    value: Value,
) -> Result<(), NativeError> {
    let o = host.obj(v)?;
    let x = host.obj(&value)?;
    o.set_item((i, j), x).map_err(py_err)
}

pub(super) fn matrix_like(
    host: &PyHost<'_>,
    _ctx: &Context,
    like: &Value,
    m: Matrix,
) -> Result<Value, NativeError> {
    let cls = host.obj(like)?.get_type();
    let r = cls
        .call_method1(
            pyo3::intern!(host.py, "_fromrs"),
            (crate::matrices::dense::out(m),),
        )
        .map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn class_matrix(
    host: &PyHost<'_>,
    _ctx: &Context,
    cls: &Value,
    m: Matrix,
) -> Result<Value, NativeError> {
    // None: SymPy's default class, `Matrix`.
    let cls = match cls {
        Value::None => host
            .py
            .import("sympy_bela.matrices.dense")
            .and_then(|d| d.getattr("MutableDenseMatrix"))
            .map_err(py_err)?,
        cls => host.obj(cls)?,
    };
    let r = cls
        .call_method1(
            pyo3::intern!(host.py, "_fromrs"),
            (crate::matrices::dense::out(m),),
        )
        .map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn matrix_classof(
    host: &PyHost<'_>,
    _ctx: &Context,
    a: &Value,
    b: &Value,
    m: Matrix,
) -> Result<Value, NativeError> {
    let (a, b) = (host.obj(a)?, host.obj(b)?);
    // `classof(A, B)` of two matrices of one class is that class.
    let (ta, tb) = (a.get_type(), b.get_type());
    let cls = if ta.is(&tb)
        && ta
            .hasattr(pyo3::intern!(host.py, "_class_priority"))
            .unwrap_or(false)
    {
        ta.into_any()
    } else {
        static CLASSOF: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
        CLASSOF
            .get_or_try_init(host.py, || {
                host.py
                    .import("sympy_bela.matrices.utilities")
                    .and_then(|u| u.getattr("classof"))
                    .map(Bound::unbind)
            })
            .and_then(|f| f.bind(host.py).call1((a, b)))
            .map_err(py_err)?
    };
    let r = cls
        .call_method1(
            pyo3::intern!(host.py, "_fromrs"),
            (crate::matrices::dense::out(m),),
        )
        .map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

/// The native storage of a mutable matrix (its `_storage` slot), when it is
/// the binding's `DenseRep` and the class reads entries from it.
fn dense_rep<'py>(o: &Bound<'py, PyAny>) -> Option<Bound<'py, crate::matrices::rep::DenseRep>> {
    let rep = o.getattr(pyo3::intern!(o.py(), "_storage")).ok()?;
    rep.cast_into::<crate::matrices::rep::DenseRep>().ok()
}
