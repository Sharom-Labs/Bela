//! `sympy.polys.polyclasses`: `DMP`, the dense polynomial class `Poly` is
//! built on.

use pyo3::prelude::*;

mod algebra;
pub(crate) mod anp;
pub(crate) mod dmf;
mod dmp;
mod methods;
mod roots;
mod shape;

pub use dmp::{PyDMP, PyDMPBase};

static DMP_GETATTRO: pyo3::sync::PyOnceLock<usize> = pyo3::sync::PyOnceLock::new();
static DMP_IS_ZERO: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();

fn dmp_getattro(py: Python<'_>) -> usize {
    // SAFETY: the class is live and the slot identifier is stable ABI.
    unsafe {
        pyo3::ffi::PyType_GetSlot(
            py.get_type::<PyDMP>().as_type_ptr(),
            pyo3::ffi::Py_tp_getattro,
        ) as usize
    }
}

/// Pure runtime guard: a changed lookup hook is actual user customization.
pub(crate) fn default_dmp_getattro(py: Python<'_>) -> bool {
    DMP_GETATTRO
        .get(py)
        .is_some_and(|slot| *slot == dmp_getattro(py))
}

/// Pure identity check of the original data descriptor, not its result.
pub(crate) fn default_dmp_is_zero(py: Python<'_>) -> bool {
    default_dmp_getattro(py)
        && DMP_IS_ZERO.get(py).is_some_and(|original| {
            py.get_type::<PyDMP>()
                .getattr("is_zero")
                .is_ok_and(|member| member.is(original.bind(py)))
        })
}

/// `Poly.rep`: the poly's dense representation.
#[pyfunction]
fn _from_poly(f: &Bound<'_, crate::PyPoly>) -> PyDMP {
    let p = &f.get().inner;
    PyDMP::new(p.rep.clone(), p.gens.len().saturating_sub(1), p.dom.clone())
}

/// `Poly.per(rep)`: the poly of a `DMP` in the generators `gens`.
#[pyfunction]
fn _to_poly(f: &Bound<'_, PyDMP>, gens: Vec<Bound<'_, PyAny>>) -> PyResult<crate::PyPoly> {
    let f = f.get();
    let gens = crate::require_all(&gens)?;
    if gens.len() != f.lev + 1 {
        return Err(pyo3::exceptions::PyValueError::new_err(
            "the number of generators doesn't match the level",
        ));
    }
    Ok(crate::pp(bela_polytools::poly::Poly {
        rep: f.rep.clone(),
        gens,
        dom: f.dom.clone(),
    }))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // DMP is the public factory and the home of the shared methods;
    // values are instances of the Python backend's class.
    m.add_class::<dmp::PyDMPBase>()?;
    m.add_class::<PyDMP>()?;
    let dense_class = m.py().get_type::<PyDMP>();
    let is_zero = dense_class.getattr("is_zero")?.unbind();
    DMP_IS_ZERO.get_or_init(m.py(), || is_zero);
    DMP_GETATTRO.get_or_init(m.py(), || dmp_getattro(m.py()));
    m.add_class::<anp::PyANP>()?;
    m.add_function(wrap_pyfunction!(_from_poly, m)?)?;
    m.add_function(wrap_pyfunction!(_to_poly, m)?)?;
    crate::native::add_functions(m, &["init_normal_ANP"])
}
