//! Optional CPython 3.12+ metadata invalidation, resolved dynamically so the
//! extension retains its stable-ABI loadability. No object-layout pokes.
//! One watcher invalidates all compiled descriptor proofs, never math/state.
use pyo3::{ffi, prelude::*};
#[cfg(windows)]
use std::ffi::CStr;
use std::{
    ffi::c_int,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
type Watch = unsafe extern "C" fn(c_int, *mut ffi::PyObject) -> c_int;
type Add = unsafe extern "C" fn(unsafe extern "C" fn(*mut ffi::PyObject) -> c_int) -> c_int;
type Dict = unsafe extern "C" fn(*mut ffi::PyTypeObject) -> *mut ffi::PyObject;
struct Api {
    id: c_int,
    watch: Watch,
}
static API: OnceLock<Option<Api>> = OnceLock::new();
static EPOCH: AtomicU64 = AtomicU64::new(1);
unsafe extern "C" fn modified(_class: *mut ffi::PyObject) -> c_int {
    // CPython forbids modifying types or running lookups from this callback.
    EPOCH.fetch_add(1, Ordering::AcqRel);
    0
}
#[cfg(unix)]
pub(super) fn process_library() -> Option<libloading::Library> {
    Some(libloading::os::unix::Library::this().into())
}
#[cfg(windows)]
pub(super) fn process_library() -> Option<libloading::Library> {
    // SAFETY: CPython owns this immutable version string for its lifetime.
    let version = unsafe { CStr::from_ptr(ffi::Py_GetVersion()) }
        .to_str()
        .ok()?;
    let mut parts = version.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    let name = format!("python{major}{minor}.dll");
    libloading::os::windows::Library::open_already_loaded(name)
        .ok()
        .map(Into::into)
}
#[cfg(not(any(unix, windows)))]
pub(super) fn process_library() -> Option<libloading::Library> {
    None
}
fn api(py: Python<'_>) -> Option<&'static Api> {
    API.get_or_init(|| {
        let library = process_library()?;
        // Optional documented CPython API; not an assumption about tp_* layout.
        // Calls occur attached to the GIL (the abi3 extension requires the GIL).
        unsafe {
            let add = *library.get::<Add>(b"PyType_AddWatcher\0").ok()?;
            let watch = *library.get::<Watch>(b"PyType_Watch\0").ok()?;
            let id = add(modified);
            if id < 0 {
                drop(PyErr::fetch(py));
                return None;
            }
            // CPython remains loaded for the lifetime of the running interpreter.
            Some(Api { id, watch })
        }
    })
    .as_ref()
}
/// Resolve a private, exact builtin weak reference without a Python call.
/// Callers still validate epochs and identity; this retains no target object.
pub(super) fn weak_matches(
    reference: &Bound<'_, pyo3::types::PyAny>,
    target: &Bound<'_, pyo3::types::PyAny>,
) -> PyResult<bool> {
    use pyo3::types::{PyWeakrefMethods, PyWeakrefReference};
    Ok(reference
        .cast_exact::<PyWeakrefReference>()?
        .upgrade()
        .is_some_and(|value| value.is(target)))
}

pub(crate) fn epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}
pub(crate) fn watch(class: &Bound<'_, pyo3::types::PyType>) -> bool {
    let Some(api) = api(class.py()) else {
        return false;
    };
    // SAFETY: attached, live exact type, watcher id allocated above.
    if unsafe { (api.watch)(api.id, class.as_ptr()) } < 0 {
        drop(PyErr::fetch(class.py()));
        return false;
    }
    true
}
pub(crate) fn dictionary<'py>(class: &Bound<'py, PyAny>) -> Option<Bound<'py, PyAny>> {
    // 3.11 wheels use the full CPython ABI. With the GIL held, an MRO
    // member's tp_dict can be read without invoking a metaclass descriptor.
    #[cfg(not(feature = "abi3-py312"))]
    if class.py().version_info().minor == 11 {
        class.cast::<pyo3::types::PyType>().ok()?;
        // SAFETY: the pinned object is a type and this wheel uses its ABI.
        return unsafe {
            let ty = class.as_ptr().cast::<ffi::PyTypeObject>();
            Bound::from_borrowed_ptr_or_opt(class.py(), (*ty).tp_dict)
        };
    }
    // Reading immutable type metadata must not consume a watcher id. In
    // particular it remains available when another library uses all watchers.
    static DICTIONARY: OnceLock<Option<Dict>> = OnceLock::new();
    let dictionary = DICTIONARY
        .get_or_init(|| {
            let library = process_library()?;
            // CPython remains loaded for the interpreter lifetime.
            unsafe {
                library
                    .get::<Dict>(b"PyType_GetDict\0")
                    .ok()
                    .map(|symbol| *symbol)
            }
        })
        .as_ref()?;
    // SAFETY: caller supplies an MRO member, hence a live type. PyType_GetDict
    // returns a new reference. Adopt it rather than incrementing it again:
    // leaking the dictionary also pins its opaque class handle and user type.
    unsafe { Bound::from_owned_ptr_or_opt(class.py(), dictionary(class.as_ptr().cast())) }
}
