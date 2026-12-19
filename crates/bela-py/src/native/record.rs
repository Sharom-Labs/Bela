//! Field transport; all mathematical operations live in shared kernels.
use pyo3::prelude::*;
use bela_native::record::{self, Codec, State};
#[pyclass(name = "_SharedRecord", module = "sympy_bela._sympy_bela", weakref)]
pub(crate) struct Record {
    pub state: State,
}
#[pymethods]
impl Record {
    #[new]
    #[pyo3(signature=(kind, fields=None))]
    pub(super) fn new(
        kind: &str,
        fields: Option<Vec<(String, Bound<'_, PyAny>)>>,
        py: Python<'_>,
    ) -> PyResult<Self> {
        let state = record::new(kind, Vec::new()).map_err(|e| super::error(py, e))?;
        for (name, value) in fields.unwrap_or_default() {
            store(py, &state, name, &value)?;
        }
        Ok(Self { state })
    }
    fn __copy__(&self, py: Python<'_>) -> PyResult<Self> {
        Ok(Self {
            state: record::copy(&self.state, false).map_err(|e| super::error(py, e))?,
        })
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, pyo3::types::PyTuple>> {
        let py = slf.py();
        let (kind, fields) = {
            let r = slf.borrow();
            let kind = r.state.object().kind();
            let fields = r
                .state
                .lock()
                .map_err(|_| {
                    pyo3::exceptions::PyRuntimeError::new_err("shared record state poisoned")
                })?
                .fields
                .clone();
            (kind, fields)
        };
        let fields = bela_native::Value::List(
            fields
                .into_iter()
                .map(|(k, v)| bela_native::Value::Tuple(vec![bela_native::Value::str(&k), v]))
                .collect(),
        );
        let args = (kind, super::value_to_py(py, fields, None)?).into_pyobject(py)?;
        pyo3::types::PyTuple::new(py, [slf.get_type().into_any(), args.into_any()])
    }
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        if !self.state.uniquely_owned() {
            return Ok(());
        }
        if let Ok(guard) = self.state.lock() {
            for (_, value) in guard.fields.iter().chain(guard.origins.iter()) {
                let value = if let bela_native::Value::ClassIdentity(class) = value {
                    if std::sync::Arc::strong_count(class) == 1 {
                        class.original().unwrap_or(value)
                    } else {
                        value
                    }
                } else {
                    value
                };
                if let bela_native::Value::Foreign(f) = value
                    && let Some(object) = f.downcast_ref::<super::convert::PyObj>()
                {
                    visit.call(&object.0)?;
                }
            }
        }
        Ok(())
    }
    fn __clear__(&mut self) {
        if !self.state.uniquely_owned() {
            return;
        }
        let previous = self.state.lock().ok().map(|mut guard| {
            (
                std::mem::take(&mut guard.fields),
                std::mem::take(&mut guard.origins),
            )
        });
        drop(previous);
    }
    pub(super) fn get<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let (value, revision, has_origin) =
            record::runtime_field(&self.state, name).map_err(|e| {
                if matches!(&e, bela_native::NativeError::Core(bela_core::Error::Type(message)) if message == &format!("missing shared field {name}")) {
                    pyo3::exceptions::PyAttributeError::new_err(name.to_string())
                } else { super::error(py,e) }
            })?;
        if let bela_native::Value::Shared(object) = &value
            && let Some(state) = object.typed::<bela_native::physics_data::Container>()
        {
            bela_native::physics_data::read(&state).map_err(|e| super::error(py, e))?;
        }
        let native_class = if let bela_native::Value::ClassIdentity(class) = &value {
            bela_native::ops::control_state_native_class_name(class)
        } else {
            None
        };
        let result = if let Some(name) = native_class {
            crate::wrappers::registered_class(py, name)
                .ok_or_else(|| {
                    pyo3::exceptions::PyTypeError::new_err("unregistered native control class")
                })?
                .into_any()
        } else {
            super::value_to_py(py, value, None)?
        };
        let retains_origin = match codec(&self.state) {
            Codec::Cartan => true,
            Codec::Owner(key) => (super::codecs::record_codec(key)?.retains_origin)(name),
            Codec::Plain | Codec::Children => false,
        };
        if retains_origin && !has_origin {
            record::cache_origin(
                &self.state,
                name,
                revision,
                super::free_groups::raw(result.clone()),
            )
            .map_err(|e| super::error(py, e))?;
        }
        Ok(result)
    }
    pub(super) fn set(&self, name: String, value: &Bound<'_, PyAny>) -> PyResult<()> {
        store(value.py(), &self.state, name, value)
    }
}

// Scalar provenance is transport metadata. Mutable runtime-only fields stay
// opaque rather than publishing a stale portable container snapshot.
fn store(py: Python<'_>, state: &State, name: String, value: &Bound<'_, PyAny>) -> PyResult<()> {
    match codec(state) {
        Codec::Owner(key) => (super::codecs::record_codec(key)?.store)(py, state, name, value),
        Codec::Children => store_children(py, state, name, value),
        Codec::Plain => record::set(state, name, super::physics_data::encode(value)?)
            .map_err(|e| super::error(py, e)),
        Codec::Cartan => store_cartan(py, state, name, value),
    }
}

fn codec(state: &State) -> Codec {
    record::kind(state.object().kind())
        .expect("a declared record kind")
        .codec
}

fn store_children(
    py: Python<'_>,
    state: &State,
    name: String,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    // Basic-backed general children must retain their instance, not just
    // the immutable expression projection produced by the legacy codec.
    let native = if value.cast::<crate::PyExpr>().is_ok()
        && let Some(object) = super::object::adopt(value)?
    {
        bela_native::Value::Shared(object)
    } else {
        match super::shared::extract(value)? {
            Some(object) if record::is_cartan(object.kind()) && value.cast::<Record>().is_err() => {
                bela_native::Value::Shared(object)
            }
            Some(_) => super::free_groups::raw(value.clone()),
            None => super::physics_data::encode(value)?,
        }
    };
    record::set_runtime(
        state,
        name,
        native,
        Some(super::free_groups::raw(value.clone())),
    )
    .map_err(|e| super::error(py, e))
}

fn store_cartan(
    py: Python<'_>,
    state: &State,
    name: String,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let raw = super::free_groups::raw(value.clone());
    let encoded = if let Ok(text) = value.cast_exact::<pyo3::types::PyString>() {
        bela_native::Value::str(&text.to_string_lossy())
    } else {
        super::to_value(value)?
    };
    let native = match encoded {
        bela_native::Value::Expr(e)
            if record::is_cartan(bela_core::order::class_name(&e))
                || value.get_type().hasattr("_shared_state")?
                || !value
                    .get_type()
                    .getattr("__module__")?
                    .extract::<String>()
                    .is_ok_and(|m| m == "sympy_bela" || m.starts_with("sympy_bela."))
                || bela_matrices::expressions::is_explicit(&e) =>
        {
            raw.clone()
        }
        v @ (bela_native::Value::Int(_)
        | bela_native::Value::Bool(_)
        | bela_native::Value::Float(_)
        | bela_native::Value::Str(_)
        | bela_native::Value::Expr(_)
        | bela_native::Value::None) => v,
        _ => raw.clone(),
    };
    let origin = (!matches!(native, bela_native::Value::Foreign(_))).then_some(raw);
    record::set_runtime(state, name, native, origin).map_err(|e| super::error(py, e))
}
