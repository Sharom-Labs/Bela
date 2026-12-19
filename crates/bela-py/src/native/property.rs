//! Mechanical publication of shared ClassSpec data descriptors.
use pyo3::{prelude::*, types::PyType};

#[pyclass(frozen, name = "_NativeProperty", module = "sympy_bela._sympy_bela")]
struct NativeProperty {
    spec: &'static bela_native::object::class::ClassSpec,
    name: String,
}

#[pymethods]
impl NativeProperty {
    fn __get__<'py>(
        this: PyRef<'py, Self>,
        instance: Option<&Bound<'py, PyAny>>,
        owner: Option<&Bound<'py, PyType>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let _ = owner;
        let Some(instance) = instance.filter(|value| !value.is_none()) else {
            let py = this.py();
            return Ok(this.into_pyobject(py)?.into_any());
        };
        let py = instance.py();
        let receiver = super::convert::retained_value(instance);
        let property = bela_native::object::class::find_property(this.spec, &this.name)
            .expect("validated native descriptor");
        let result = super::with_ctx(py, |c| (property.get)(c, &receiver))?;
        super::value_to_py(py, result, Some(instance))
    }

    fn __set__(&self, instance: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let property = bela_native::object::class::find_property(self.spec, &self.name)
            .expect("validated native descriptor");
        let Some(set) = property.set else {
            return Err(pyo3::exceptions::PyAttributeError::new_err(format!(
                "property '{}' has no setter",
                self.name
            )));
        };
        let receiver = super::convert::retained_value(instance);
        let value = super::convert::retained_value(value);
        super::with_ctx(instance.py(), |c| set(c, &receiver, value))
    }
}

/// PRIVATE_FUNCTIONS: publish a shared ClassSpec property as a Python data
/// descriptor. Allocation/binding metadata only; no mathematical fallback.
#[pyfunction]
fn _native_property(class_key: &str, name: &str) -> PyResult<NativeProperty> {
    let spec = bela_native::object::class::spec(class_key)
        .ok_or_else(|| pyo3::exceptions::PyValueError::new_err("unknown native class"))?;
    if bela_native::object::class::find_property(spec, name).is_none() {
        return Err(pyo3::exceptions::PyValueError::new_err(
            "unknown native property",
        ));
    }
    Ok(NativeProperty {
        spec,
        name: name.into(),
    })
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<NativeProperty>()?;
    module.add_function(wrap_pyfunction!(_native_property, module)?)
}
