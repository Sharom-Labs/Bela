//! Mechanical category-class registration and the remaining legacy adapters.
mod diagram;
mod grid;
mod morphisms;
mod xypic;

use super::opaque::PyOpaqueClass;
use super::{ctx, err, take_callback_error};
use pyo3::prelude::*;
use bela_categories::Cat;
use bela_categories::Classes;
use bela_native::ops::categories_context_tier2 as registry;

fn with_cat<T>(f: impl FnOnce(&Cat<'_>) -> PyResult<T>) -> PyResult<T> {
    registry::with_cat(ctx(), f)
}
fn check<T>(r: bela_core::Result<T>) -> PyResult<T> {
    take_callback_error()?;
    r.map_err(err)
}

#[pyfunction]
fn _cat_register(
    identity: &PyOpaqueClass,
    named: &PyOpaqueClass,
    composite: &PyOpaqueClass,
    diagram: &PyOpaqueClass,
    dict: &PyOpaqueClass,
    class: &PyOpaqueClass,
) {
    registry::register(Classes::new(
        identity.class().clone(),
        named.class().clone(),
        composite.class().clone(),
        diagram.class().clone(),
        dict.class().clone(),
        class.class().clone(),
    ));
}
#[pyfunction]
fn _cat_role(class: &PyOpaqueClass, role: &str) -> PyResult<()> {
    registry::register_role(class.class().clone(), role).map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_cat_register, m)?)?;
    m.add_function(wrap_pyfunction!(_cat_role, m)?)?;
    morphisms::register(m)?;
    diagram::register(m)?;
    grid::register(m)?;
    xypic::register(m)?;
    Ok(())
}
