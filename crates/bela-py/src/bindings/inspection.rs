//! inspection adapter support.

use crate::*;

/// Distinct subexpression objects of `roots`, children before parents.
#[pyfunction]
pub(crate) fn post_order(roots: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    Ok(traverse::post_order_objects(&exprs(roots)?)
        .into_iter()
        .map(Out)
        .collect())
}

/// Operation counts for a list of expressions. See `sympy_bela.engine.stats`
/// (bound as `node_stats`: `sympy_bela._sympy_bela.stats` is the `sympy.stats` port).
#[pyfunction]
#[pyo3(name = "node_stats")]
pub(crate) fn stats<'py>(
    py: Python<'py>,
    roots: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let roots = exprs(roots)?;
    let s = py.detach(|| bela_core::stats::stats(&roots));
    let ops = PyDict::new(py);
    for (&(op, arity), c) in &s.ops {
        ops.set_item((op.name(), arity), (c.dag, c.tree))?;
    }
    let out = PyDict::new(py);
    out.set_item("ops", ops)?;
    out.set_item("dag_nodes", s.dag_nodes)?;
    out.set_item("tree_nodes", s.tree_nodes)?;
    out.set_item("dag_ops", s.dag_ops())?;
    out.set_item("tree_ops", s.tree_ops())?;
    Ok(out)
}

/// Number of live nodes in the global context.
#[pyfunction]
pub(crate) fn live_nodes() -> usize {
    // Count the nodes the caller holds, not the caches' (as the C API's
    // `bela_context_len`; see `clear_caches`), and not the objects held
    // for the cached constructors.
    crate::node_state::release_held();
    bela_core::clear_caches();
    ctx().len()
}
