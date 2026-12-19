//! Builtin physics-container views. Only data transport lives here.
use pyo3::{
    prelude::*,
    types::{PyDict, PyList, PyTuple},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};
use bela_native::{
    Value,
    physics_data::{self, Container, Origin, State},
};

// Builtin lists/dicts cannot be weak-referenced. Weak native owners avoid
// pinning either the container or its contents solely for view identity.
type Views = HashMap<usize, bela_native::shared::WeakObject>;
fn views() -> &'static Mutex<Views> {
    static VIEWS: OnceLock<Mutex<Views>> = OnceLock::new();
    VIEWS.get_or_init(Default::default)
}
fn register(id: usize, state: &State) {
    let mut views = views().lock().unwrap();
    if views.len() % 256 == 255 {
        views.retain(|_, value| value.is_alive());
    }
    views.insert(id, state.object().downgrade());
}

#[derive(Debug)]
struct PythonOrigin(Value);
impl PythonOrigin {
    fn new(object: &Bound<'_, PyAny>) -> Self {
        Self(super::free_groups::raw(object.clone()))
    }
    fn bind<'py>(&self, py: Python<'py>) -> Bound<'py, PyAny> {
        super::convert::foreign(py, &self.0).expect("container origin")
    }
}
impl Origin for PythonOrigin {
    fn read(&self) -> bela_native::Result<Value> {
        crate::host_attach(|py| {
            contents(&super::convert::foreign(py, &self.0).expect("container origin"))
                .map_err(super::host::py_err)
        })
    }
    fn write(&self, value: &Value) -> bela_native::Result<()> {
        crate::host_attach(|py| {
            let object = super::convert::foreign(py, &self.0).expect("container origin");
            match value {
                Value::List(items) => {
                    let items = items
                        .iter()
                        .cloned()
                        .map(|v| super::value_to_py(py, v, None))
                        .collect::<PyResult<Vec<_>>>()?;
                    let list = object.cast::<PyList>()?;
                    list.set_slice(0, list.len(), &PyList::new(py, items)?.into_any())?;
                }
                Value::Dict(items) => {
                    let items = items
                        .iter()
                        .cloned()
                        .map(|(k, v)| {
                            Ok((
                                super::value_to_py(py, k, None)?,
                                super::value_to_py(py, v, None)?,
                            ))
                        })
                        .collect::<PyResult<Vec<_>>>()?;
                    let dict = object.cast::<PyDict>()?;
                    dict.clear();
                    for (key, value) in items {
                        dict.set_item(key, value)?;
                    }
                }
                _ => {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "immutable physics container",
                    ));
                }
            }
            Ok(())
        })
        .map_err(super::host::py_err)
    }
    fn object(&self) -> Value {
        self.0.clone()
    }
    fn item(&self, index: &Value) -> Option<bela_native::Result<Value>> {
        Some(
            crate::host_attach(|py| {
                let index = super::value_to_py(py, index.clone(), None)?;
                encode(&self.bind(py).get_item(index)?)
            })
            .map_err(super::host::py_err),
        )
    }
    fn set_item(&self, index: &Value, value: &Value) -> Option<bela_native::Result<()>> {
        Some(
            crate::host_attach(|py| {
                let index = super::value_to_py(py, index.clone(), None)?;
                let value = super::value_to_py(py, value.clone(), None)?;
                self.bind(py).set_item(index, value)
            })
            .map_err(super::host::py_err),
        )
    }
    fn mapping_iter(
        &self,
        projection: bela_native::container_protocol::Projection,
    ) -> Option<bela_native::Result<Value>> {
        use bela_native::container_protocol::Projection;
        Some(
            crate::host_attach(|py| {
                self.bind(py).cast_exact::<PyDict>()?;
                let iterator = self
                    .bind(py)
                    .call_method0(match projection {
                        Projection::Keys => "keys",
                        Projection::Values => "values",
                        Projection::Items => "items",
                    })?
                    .try_iter()?
                    .unbind();
                Ok(Value::iter(move || {
                    crate::host_attach(|py| {
                        use pyo3::types::PyIterator;
                        let mut iterator: Bound<'_, PyIterator> = iterator.bind(py).clone();
                        iterator.next().map(|item| encode(&item?)).transpose()
                    })
                    .map_err(super::host::py_err)
                }))
            })
            .map_err(super::host::py_err),
        )
    }
}

fn contents(object: &Bound<'_, PyAny>) -> PyResult<Value> {
    if let Ok(list) = object.cast_exact::<PyList>() {
        return Ok(Value::List(
            list.iter().map(|v| encode(&v)).collect::<PyResult<_>>()?,
        ));
    }
    if let Ok(tuple) = object.cast_exact::<PyTuple>() {
        return Ok(Value::Tuple(
            tuple.iter().map(|v| encode(&v)).collect::<PyResult<_>>()?,
        ));
    }
    let dict = object.cast_exact::<PyDict>()?;
    Ok(Value::Dict(
        dict.iter()
            .map(|(k, v)| Ok((encode(&k)?, encode(&v)?)))
            .collect::<PyResult<_>>()?,
    ))
}

pub(super) fn encode(object: &Bound<'_, PyAny>) -> PyResult<Value> {
    if let Ok(number) = object.cast_exact::<pyo3::types::PyFloat>() {
        return Ok(Value::Float(number.value()));
    }
    if let Ok(text) = object.cast_exact::<pyo3::types::PyString>() {
        if let Ok(text) = text.to_str() {
            return Ok(Value::str(text));
        }
    }
    if !(object.is_exact_instance_of::<PyList>()
        || object.is_exact_instance_of::<PyDict>()
        || object.is_exact_instance_of::<PyTuple>())
    {
        return super::to_value(object);
    }
    // Registration precedes child traversal, so recursive container aliases
    // remain handles rather than recursively copied snapshots.
    let id = object.as_ptr() as usize;
    if let Some(owner) = lookup(object) {
        if let Some(state) = owner.typed::<Container>() {
            return Ok(Value::Shared(state.object()));
        }
    }
    let value = if object.is_exact_instance_of::<PyList>() {
        Value::List(vec![])
    } else if object.is_exact_instance_of::<PyDict>() {
        Value::Dict(vec![])
    } else {
        Value::Tuple(vec![])
    };
    let state = physics_data::new(value).map_err(|e| super::error(object.py(), e))?;
    physics_data::attach(&state, Arc::new(PythonOrigin::new(&object)))
        .map_err(|e| super::error(object.py(), e))?;
    register(id, &state);
    Ok(Value::Shared(state.object()))
}

pub(super) fn object(py: Python<'_>, state: State) -> PyResult<Bound<'_, PyAny>> {
    if let Some(origin) = physics_data::origin(&state).map_err(|e| super::error(py, e))? {
        return super::value_to_py(py, origin.object(), None);
    }
    let value = physics_data::read(&state).map_err(|e| super::error(py, e))?;
    let object = super::value_to_py(py, value, None)?;
    physics_data::attach(&state, Arc::new(PythonOrigin::new(&object)))
        .map_err(|e| super::error(py, e))?;
    register(object.as_ptr() as usize, &state);
    Ok(object)
}

pub(super) fn lookup(object: &Bound<'_, PyAny>) -> Option<bela_native::shared::SharedObject> {
    let weak = views()
        .lock()
        .unwrap()
        .get(&(object.as_ptr() as usize))
        .cloned();
    weak.and_then(|value| value.upgrade())
}
