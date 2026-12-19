//! Checked type-call transport for an owner-supplied native constructor program.
//! No argument policy or family-specific constructor behavior lives here.
use super::*;
use pyo3::types::{PyDict, PyTuple, PyType};

fn staticmethod_type() -> Option<usize> {
    static TYPE: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *TYPE.get_or_init(|| {
        let library = super::super::type_watch::process_library()?;
        // Optional documented CPython metadata, never Python compilation or
        // a lookup of replaceable builtins.staticmethod. Missing metadata
        // declines the constructor optimization, leaving ordinary type_call.
        // SAFETY: the builtin type remains loaded for the interpreter lifetime.
        unsafe {
            let pointer = *library
                .get::<*mut pyo3::ffi::PyTypeObject>(b"PyStaticMethod_Type\0")
                .ok()?;
            (!pointer.is_null()).then_some(pointer as usize)
        }
    })
}

struct NewProof {
    epoch: u64,
    class: Py<pyo3::types::PyWeakrefReference>, // exact private weak reference; never retains a class
}
type Proofs = hashbrown::HashMap<(usize, usize), NewProof>;
fn new_proofs() -> &'static std::sync::Mutex<Proofs> {
    static PROOFS: std::sync::OnceLock<std::sync::Mutex<Proofs>> = std::sync::OnceLock::new();
    PROOFS.get_or_init(Default::default)
}
fn selected_new(
    py: Python<'_>,
    cls: &Bound<'_, PyType>,
    expected: &'static bela_native::Op,
) -> PyResult<bool> {
    let key = (
        cls.as_ptr() as usize,
        expected as *const bela_native::Op as usize,
    );
    let epoch = super::super::type_watch::epoch();
    let prior = new_proofs()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .filter(|proof| proof.epoch == epoch)
        .map(|proof| proof.class.clone_ref(py));
    if let Some(prior) = prior
        && super::protocol_modules::upgrade(prior.bind(py)).is_some_and(|class| class.is(cls))
    {
        return Ok(true);
    }
    let mro = cls.getattr("__mro__")?;
    let mro = mro.cast::<PyTuple>()?;
    let watched = mro
        .iter()
        .map(|base| {
            let Ok(class) = base.cast::<PyType>() else {
                return false;
            };
            // A persistent proof cannot skip potential non-string-key equality
            // during later namespace lookups. Cache only inert key shapes.
            let string_keys = super::super::type_watch::dictionary(&base)
                .and_then(|dictionary| dictionary.cast_into::<PyDict>().ok())
                .is_some_and(|dictionary| super::string_keyed(&dictionary));
            super::super::type_watch::watch(class) && string_keys
        })
        .fold(true, |all, watched| all & watched);
    let epoch = super::super::type_watch::epoch();
    let mut found = None;
    for base in mro.iter() {
        let dict = base.getattr("__dict__")?;
        match dict.get_item("__new__") {
            Ok(raw) => {
                found = Some(raw);
                break;
            }
            Err(e) if e.is_instance_of::<pyo3::exceptions::PyKeyError>(py) => {}
            Err(e) => return Err(e),
        }
    }
    let Some(mut raw) = found else {
        return Ok(false);
    };
    let is_static =
        staticmethod_type().is_some_and(|pointer| raw.get_type().as_ptr() as usize == pointer);
    if is_static {
        raw = raw.getattr("__func__")?;
    }
    if !super::super::method::operation(&raw).is_some_and(|op| std::ptr::eq(op, expected)) {
        return Ok(false);
    }
    // Exact type's lookup of this proven builtin staticmethod invokes only
    // staticmethod's immutable descriptor, returning its wrapped object. It
    // arms the MRO version tags without invoking the function or user code.
    if watched && is_static {
        let _ = cls.getattr("__new__")?;
        let weak = pyo3::types::PyWeakrefReference::new(cls)?.unbind();
        if super::super::type_watch::epoch() == epoch {
            let mut proofs = new_proofs().lock().unwrap_or_else(|e| e.into_inner());
            if proofs.len() >= 256 {
                proofs.clear();
            }
            proofs.insert(key, NewProof { epoch, class: weak });
        }
    }
    Ok(true)
}

pub(super) fn run(
    host: &PyHost<'_>,
    c: &bela_native::Ctx<'_>,
    class: &Value,
    expected: &'static bela_native::Op,
    program: &'static bela_native::Op,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Option<Value>, NativeError> {
    let cls = host.obj(class)?;
    let Ok(cls) = cls.cast::<PyType>() else {
        return Ok(None);
    };
    let py = host.py;
    // A custom metaclass must retain its own call slot, with no probing of
    // user descriptors. Exact type's dictionary/MRO descriptors are immutable.
    if !cls.get_type().is(py.get_type::<PyType>()) {
        return Ok(None);
    }
    if !selected_new(py, cls, expected).map_err(py_err)? {
        return Ok(None);
    }
    // Retain the physical objects for init (boxing again can change identity).
    // For an opaque-borrowing program, an existing foreign operand already is
    // the ordinary argument codec's result; do not wrap that same object twice.
    // All other values still enter the table-selected codec here.
    let positional_objects = args
        .iter()
        .map(|value| host.obj(value))
        .collect::<Result<Vec<_>, _>>()?;
    let keyword_objects = kwargs
        .iter()
        .map(|(name, value)| host.obj(value).map(|object| (name.as_str(), object)))
        .collect::<Result<Vec<_>, _>>()?;
    let encode = |value: &Value, object: &Bound<'_, PyAny>| {
        if program.borrow_objects && matches!(value, Value::Foreign(_)) {
            Ok(value.clone())
        } else {
            super::super::convert::argument(program, object)
        }
    };
    let positional = std::iter::once((class, cls.as_any()))
        .chain(args.iter().zip(positional_objects.iter()))
        .map(|(value, object)| encode(value, object))
        .collect::<PyResult<Vec<_>>>()
        .map_err(py_err)?;
    let keywords = kwargs
        .iter()
        .zip(keyword_objects.iter())
        .map(|((_, value), (name, object))| encode(value, object).map(|value| (*name, value)))
        .collect::<PyResult<Vec<_>>>()
        .map_err(py_err)?;
    let bound = bela_native::bind(program, positional, keywords)?;
    let value = program.run(c, &bound)?;
    let object = host.obj(&value)?;
    // CPython type_call uses the returned object's actual tp_init, only if
    // the result is a real subtype of cls. This also handles descriptors,
    // instance __getattribute__ overrides, and init replacement during new.
    unsafe {
        if pyo3::ffi::PyType_IsSubtype(object.get_type().as_type_ptr(), cls.as_type_ptr()) != 0 {
            let slot =
                pyo3::ffi::PyType_GetSlot(object.get_type().as_type_ptr(), pyo3::ffi::Py_tp_init);
            // Genuine object.__init__ is a no-op for a type with a custom
            // __new__. Check both *live* slots: new may have replaced either
            // during its callbacks. All other initializers keep normal calls.
            let object_type = py.get_type::<PyAny>();
            let object_init =
                pyo3::ffi::PyType_GetSlot(object_type.as_type_ptr(), pyo3::ffi::Py_tp_init);
            let object_new =
                pyo3::ffi::PyType_GetSlot(object_type.as_type_ptr(), pyo3::ffi::Py_tp_new);
            let plain_init = slot == object_init
                && pyo3::ffi::PyType_GetSlot(object.get_type().as_type_ptr(), pyo3::ffi::Py_tp_new)
                    != object_new;
            if !slot.is_null() && !plain_init {
                let init: unsafe extern "C" fn(
                    *mut pyo3::ffi::PyObject,
                    *mut pyo3::ffi::PyObject,
                    *mut pyo3::ffi::PyObject,
                ) -> std::ffi::c_int = std::mem::transmute(slot);
                let positional = PyTuple::new(py, positional_objects.iter()).map_err(py_err)?;
                let keywords = PyDict::new(py);
                for (name, object) in &keyword_objects {
                    keywords.set_item(*name, object).map_err(py_err)?;
                }
                let keyword_ptr = if kwargs.is_empty() {
                    std::ptr::null_mut()
                } else {
                    keywords.as_ptr()
                };
                if init(object.as_ptr(), positional.as_ptr(), keyword_ptr) < 0 {
                    return Err(py_err(PyErr::fetch(py)));
                }
            }
        }
    }
    Ok(Some(value))
}
