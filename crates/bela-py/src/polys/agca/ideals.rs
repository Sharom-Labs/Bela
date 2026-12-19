//! Transient mathematical ideal snapshots; public classes own general state.
use pyo3::prelude::*;
use std::sync::Arc;
use bela_polys::{agca::Module, domain::Dom};

pub struct PyIdeal;
impl PyIdeal {
    pub(crate) fn is_instance(obj: &Bound<'_, PyAny>) -> PyResult<bool> {
        let cls = obj
            .py()
            .import("sympy_bela.polys.agca.ideals")?
            .getattr("Ideal")?;
        obj.is_instance(&cls)
    }
    pub(crate) fn wrap(py: Python<'_>, ring: Dom, m: Arc<Module>) -> PyResult<Bound<'_, PyAny>> {
        Self::from_data(py, Arc::new(bela_native::IdealValue { ring, m }))
    }
    pub(crate) fn from_data(
        py: Python<'_>,
        data: Arc<bela_native::IdealValue>,
    ) -> PyResult<Bound<'_, PyAny>> {
        let cls = py
            .import("sympy_bela.polys.agca.ideals")?
            .getattr("ModuleImplementedIdeal")?;
        cls.call1((
            crate::polys::domains::wrap_dom(py, data.ring.clone())?,
            super::modules::wrap_module(py, data.m.clone())?,
        ))
    }
    pub(crate) fn snapshot(obj: &Bound<'_, PyAny>) -> PyResult<Arc<bela_native::IdealValue>> {
        let ring = crate::polys::domains::dom_of(&obj.getattr("ring")?)?;
        let m = super::modules::module_of(&obj.getattr("_module")?)?;
        Ok(Arc::new(bela_native::IdealValue { ring, m }))
    }
}
