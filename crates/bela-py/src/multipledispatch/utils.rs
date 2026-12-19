//! `sympy_bela._sympy_bela.multipledispatch.utils`: union-type expansion,
//! topological sort and grouping.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
use bela_multipledispatch::expand::Entry;
use bela_multipledispatch::expand::expand;
use bela_multipledispatch::toposort::toposort;

/// The signatures a signature with union entries (tuples of types)
/// stands for, the first entry varying fastest.
pub(crate) fn expand_sig<'py>(sig: &[Bound<'py, PyAny>]) -> PyResult<Vec<Vec<Bound<'py, PyAny>>>> {
    let entries = sig
        .iter()
        .map(|t| match t.cast::<PyTuple>() {
            Ok(alts) => Entry::Union(alts.iter().collect()),
            Err(_) => Entry::One(t.clone()),
        })
        .collect::<Vec<_>>();
    Ok(expand(&entries))
}

/// The keys and values of `edges` (`{a: [b, c]}`: `b` and `c` after
/// `a`) in topological order.
#[pyfunction]
fn _toposort<'py>(edges: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyList>> {
    let py = edges.py();
    let index = PyDict::new(py);
    let mut nodes: Vec<Bound<'py, PyAny>> = Vec::new();
    let mut id = |x: Bound<'py, PyAny>| -> PyResult<usize> {
        if let Some(i) = index.get_item(&x)? {
            return i.extract();
        }
        index.set_item(&x, nodes.len())?;
        nodes.push(x);
        Ok(nodes.len() - 1)
    };
    let mut keys = Vec::new();
    let mut succs: Vec<(usize, Vec<usize>)> = Vec::new();
    for key in edges.try_iter()? {
        let key = key?;
        let k = id(key.clone())?;
        let after = edges
            .get_item(&key)?
            .try_iter()?
            .map(|v| id(v?))
            .collect::<PyResult<_>>()?;
        keys.push(k);
        succs.push((k, after));
    }
    let mut out = vec![Vec::new(); nodes.len()];
    for (k, after) in succs {
        out[k] = after;
    }
    let order = toposort(&out, &keys).map_err(|_| PyValueError::new_err("Input has cycles"))?;
    PyList::new(py, order.into_iter().map(|i| nodes[i].clone()))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_toposort, m)?)?;
    Ok(())
}
