//! Bindings for `bela-combinatorics`, used by `python/sympy_bela/combinatorics/`.
//!
//! A `Permutation` is an opaque atom whose one hidden argument is a `Str`
//! holding its array form, so equal permutations are the same node; its
//! engine-owned state (the array form and SymPy's caches) is leased by
//! the instance's `_p` view, rebuilt when an instance comes back
//! from Rust without it. A `PermutationGroup` is an opaque node over its
//! generators; its `PermGroup` state is kept beside the node by
//! `bela_native::ops::combinatorics::group_state`, where the native
//! operations reach it too.
//!
//! Random numbers come from `sympy_bela._random` (SymPy's seeded generator),
//! called back for each draw.

use std::sync::OnceLock;

use pyo3::exceptions::{PyIndexError, PyNotImplementedError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyType;
use bela_combinatorics::perm::Af;
use bela_combinatorics::{Error as CError, ErrorKind};
use bela_native::ops::combinatorics::group_state as gstate;

use super::opaque::PyOpaqueClass;

pub(crate) mod coset_table;
pub(crate) mod cycle;
pub(crate) mod homomorphisms;
mod perm;
pub(crate) use perm::is_sequence;
pub(crate) mod prufer;
pub(crate) mod rewriting;
pub(crate) mod subsets;

/// The classes the bindings build instances of.
struct Classes {
    perm: Py<PyType>,
    _cycle: Py<PyType>,
}

static CLASSES: OnceLock<Classes> = OnceLock::new();
static GROUP: OnceLock<Py<PyType>> = OnceLock::new();

fn classes() -> PyResult<&'static Classes> {
    CLASSES
        .get()
        .ok_or_else(|| PyValueError::new_err("sympy_bela.combinatorics is not initialized"))
}

/// Register permutations without loading the group algorithms.
#[pyfunction]
fn _comb_init_perm(py: Python<'_>, perm: Py<PyType>, cycle: Py<PyType>) -> PyResult<()> {
    let h = pyo3::types::PyString::new(py, "Permutation").hash()?;
    bela_combinatorics::pyset::set_perm_name_hash(h as i64);
    bela_matrices::expressions::permutation::set_permutation_class(handle(perm.bind(py))?);
    let native_perm = crate::native::to_value(perm.bind(py).as_any())?;
    let native_cycle = crate::native::to_value(cycle.bind(py).as_any())?;
    let dict = crate::native::to_value(py.get_type::<pyo3::types::PyDict>().as_any())?;
    let int = crate::native::to_value(py.get_type::<pyo3::types::PyInt>().as_any())?;
    let float = crate::native::to_value(py.get_type::<pyo3::types::PyFloat>().as_any())?;
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_cb1_classes::remember(c, &native_perm, &native_cycle)?;
        bela_native::ops::slim_cb1_classes::remember_builtins(c, dict, int, float)
    })?;
    let _ = CLASSES.set(Classes {
        perm,
        _cycle: cycle,
    });
    Ok(())
}

/// `_comb_init_applied(AppliedPermutation)`: the class the matrix
/// expressions build for a permutation applied to a symbol.
#[pyfunction]
fn _comb_init_applied(cls: &Bound<'_, PyType>) -> PyResult<()> {
    bela_matrices::expressions::permutation::set_applied_permutation_class(handle(cls)?);
    Ok(())
}

/// `_comb_init(Permutation, PermutationGroup, Cycle)`.
#[pyfunction]
fn _comb_init(
    py: Python<'_>,
    perm: Py<PyType>,
    group: Py<PyType>,
    cycle: Py<PyType>,
) -> PyResult<()> {
    _comb_init_perm(py, perm, cycle)?;
    gstate::set_group_class(handle(group.bind(py))?);
    let native_group = crate::native::to_value(group.bind(py).as_any())?;
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_cb1_classes::remember_group(c, &native_group)
    })?;
    let _ = GROUP.set(group);
    Ok(())
}

pub(crate) fn cerr(e: CError) -> PyErr {
    match e.kind {
        ErrorKind::Value => PyValueError::new_err(e.message),
        ErrorKind::Type => PyTypeError::new_err(e.message),
        ErrorKind::NotImplemented => PyNotImplementedError::new_err(e.message),
        ErrorKind::Index => PyIndexError::new_err(e.message),
    }
}

/// The opaque class handle of `cls` (registering it on first use).
pub(crate) fn handle(cls: &Bound<'_, PyType>) -> PyResult<bela_core::opaque::OpaqueClass> {
    let dict = cls.getattr("__dict__")?;
    let h = match dict.get_item("_bela_class") {
        Ok(h) => h,
        Err(_) => {
            let basic = cls.py().import("sympy_bela.core.basic")?;
            basic.getattr("_opaque_register")?.call1((cls,))?
        }
    };
    let h = h.cast::<PyOpaqueClass>()?;
    Ok(h.get().class().clone())
}

/// A LaTeX printer method: the printer and the object to the LaTeX.
pub(crate) type LatexMethod = fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>) -> PyResult<String>;

/// The LaTeX printer's method for the class `name`, if it is `Cycle` or
/// `Permutation`.
pub(crate) fn latex_method(name: &str) -> Option<LatexMethod> {
    Some(match name {
        "Cycle" => cycle::latex_cycle,
        "Permutation" => cycle::latex_permutation,
        _ => return None,
    })
}

/// The state of a permutation: its array form and SymPy's caches.
#[pyclass(name = "_PermState", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyPerm {
    pub state: bela_native::ops::slim_cb1_perm_state::Handle,
}

/// Lease the engine record while retaining the runtime receiver's identity.
pub(crate) fn perm_state(
    obj: &Bound<'_, PyAny>,
) -> PyResult<bela_native::ops::slim_cb1_perm_state::Handle> {
    let value = bela_native::Value::Foreign(std::sync::Arc::new(crate::native::convert::PyObj(
        obj.clone().unbind(),
    )));
    crate::native::with_ctx(obj.py(), |c| {
        bela_native::ops::slim_cb1_perm_state::state(c, &value)
    })
}
pub(crate) fn perm_array(obj: &Bound<'_, PyAny>) -> PyResult<Af> {
    let state = perm_state(obj)?;
    let af = state
        .lock()
        .map_err(|e| crate::native::error(obj.py(), bela_native::object::poisoned(e)))?
        .af
        .clone();
    Ok(af)
}

/// Whether `obj` is a `Permutation`.
fn is_perm(obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    obj.is_instance(classes()?.perm.bind(obj.py()))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyPerm>()?;
    m.add_function(wrap_pyfunction!(_comb_init, m)?)?;
    m.add_function(wrap_pyfunction!(_comb_init_perm, m)?)?;
    m.add_function(wrap_pyfunction!(_comb_init_applied, m)?)?;
    rewriting::register(m)?;
    coset_table::register(m)?;
    homomorphisms::register(m)?;
    prufer::register(m)?;
    subsets::register(m)?;
    Ok(())
}
