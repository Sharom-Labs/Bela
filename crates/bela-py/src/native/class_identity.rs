//! Retained runtime type metadata; no constructor/math fallback lives here.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use pyo3::prelude::*;
use pyo3::types::PyType;
use bela_native::class_identity::{Class, Constructor, Identity, Info, Metadata, Token};
use bela_native::{Result, Value};

use super::convert::foreign;
use super::host::py_err;

struct RuntimeMetadata {
    original: Value,
}
impl Metadata for RuntimeMetadata {
    fn info(&self) -> Result<Info> {
        crate::host_attach(|py| {
            let class = foreign(py, &self.original).expect("retained Python class");
            Ok(Info {
                name: class
                    .getattr("__name__")
                    .map_err(py_err)?
                    .extract::<String>()
                    .map_err(py_err)?
                    .into(),
                module: class
                    .getattr("__module__")
                    .map_err(py_err)?
                    .extract::<String>()
                    .map_err(py_err)?
                    .into(),
                qualname: class
                    .getattr("__qualname__")
                    .map_err(py_err)?
                    .extract::<String>()
                    .map_err(py_err)?
                    .into(),
            })
        })
    }
    fn bases(&self) -> Result<Vec<Class>> {
        crate::host_attach(|py| {
            let class = foreign(py, &self.original).expect("retained Python class");
            let class = class.cast::<PyType>().map_err(|e| py_err(e.into()))?;
            class
                .bases()
                .iter()
                .map(|base| capture(&base).map_err(py_err))
                .collect()
        })
    }
    fn original(&self) -> Option<&Value> {
        Some(&self.original)
    }
    fn run_bound_operation(
        &self,
        op: &bela_native::Op,
        args: &bela_native::Args,
    ) -> Result<Option<Value>> {
        crate::host_attach(|py| {
            let host = super::PyHost::new(py);
            let context = bela_native::Ctx::new(crate::ctx(), &host);
            let result = op.run(&context, args);
            if result.is_ok() {
                crate::take_callback_error().map_err(py_err)?;
            }
            result
                .and_then(|value| {
                    if op.retain_runtime_result {
                        Ok(value)
                    } else {
                        super::object::native_result(py, value).map_err(py_err)
                    }
                })
                .map(Some)
        })
    }
    fn raw_subtype(&self, base: &Class) -> Option<Result<bool>> {
        let original = base.original()?;
        Some(crate::host_attach(|py| {
            let candidate = foreign(py, &self.original).expect("retained Python class");
            let base = foreign(py, original).expect("retained Python class");
            let candidate = candidate.cast::<PyType>().map_err(|e| py_err(e.into()))?;
            let base = base.cast::<PyType>().map_err(|e| py_err(e.into()))?;
            // SAFETY: both retained values have been checked as live types.
            Ok(unsafe {
                pyo3::ffi::PyType_IsSubtype(candidate.as_type_ptr(), base.as_type_ptr()) != 0
            })
        }))
    }
    fn subclass_check(&self, candidate: &Class) -> Option<Result<bool>> {
        let original = candidate.original()?;
        Some(crate::host_attach(|py| {
            let candidate = foreign(py, original).expect("retained Python class");
            let base = foreign(py, &self.original).expect("retained Python class");
            candidate
                .cast::<PyType>()
                .map_err(|e| py_err(e.into()))?
                .is_subclass(&base)
                .map_err(py_err)
        }))
    }
}

struct Entry {
    runtime: Py<PyAny>, // weakref.ref, never a strong edge to the class
    token: Arc<Token>,
    view: Weak<Identity>,
}
#[pyclass]
struct Cleanup {
    key: usize,
    token: Arc<Token>,
}
#[pymethods]
impl Cleanup {
    fn __call__(&self, _reference: &Bound<'_, PyAny>) {
        let removed = {
            let mut identities = identities().lock().unwrap_or_else(|e| e.into_inner());
            if identities
                .get(&self.key)
                .is_some_and(|entry| Arc::ptr_eq(&entry.token, &self.token))
            {
                identities.remove(&self.key)
            } else {
                None
            }
        };
        drop(removed);
    }
}
fn identities() -> &'static Mutex<HashMap<usize, Entry>> {
    static IDENTITIES: OnceLock<Mutex<HashMap<usize, Entry>>> = OnceLock::new();
    IDENTITIES.get_or_init(Default::default)
}

pub(super) fn capture(class: &Bound<'_, PyAny>) -> PyResult<Class> {
    class.cast::<PyType>()?;
    let held = class.clone();
    let class = &held;
    let py = class.py();
    let key = class.as_ptr() as usize;
    let previous = {
        let identities = identities().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = identities.get(&key) {
            if let Some(view) = entry.view.upgrade() {
                return Ok(view);
            }
            Some((entry.runtime.clone_ref(py), entry.token.clone()))
        } else {
            None
        }
    };
    let (mut runtime, mut token) = match previous {
        Some((runtime, token)) if super::type_watch::weak_matches(runtime.bind(py), class)? => {
            (runtime, token)
        }
        _ => {
            let token = Token::new();
            let cleanup = Py::new(
                py,
                Cleanup {
                    key,
                    token: token.clone(),
                },
            )?;
            // A built-in weak reference, not a replaceable module callable.
            // SAFETY: attached; class and cleanup are live borrowed objects.
            let runtime = unsafe {
                Bound::from_owned_ptr_or_err(
                    py,
                    pyo3::ffi::PyWeakref_NewRef(class.as_ptr(), cleanup.as_ptr()),
                )?
            }
            .unbind();
            (runtime, token)
        }
    };
    // Only identity and live metadata are captured. No default mathematical
    // constructor may be inferred from a class's name or module.
    let original = super::free_groups::raw(class.clone());
    let mut unused_runtime = None;
    let mut identities = identities().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(entry) = identities.get(&key) {
        if let Some(view) = entry.view.upgrade() {
            return Ok(view);
        }
        // Exact builtin weakref's primitive read cannot invoke caller code.
        // Recheck after allocation: another thread may have interned the type.
        if super::type_watch::weak_matches(entry.runtime.bind(py), class)? {
            unused_runtime = Some(std::mem::replace(&mut runtime, entry.runtime.clone_ref(py)));
            token = entry.token.clone();
        }
    }
    let captured = Identity::with_token(
        token.clone(),
        Arc::new(RuntimeMetadata { original }),
        Constructor::Unavailable,
    );
    let old = identities.insert(
        key,
        Entry {
            runtime,
            token,
            view: Arc::downgrade(&captured),
        },
    );
    drop(identities);
    drop(old);
    drop(unused_runtime);
    Ok(captured)
}
