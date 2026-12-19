//! Optional, passive CPython dictionary revision metadata.
//! No Python objects or mathematical projections are retained here. Callbacks
//! only update Rust counters, including before clear/clone/deallocation; they
//! never inspect values, run Python, modify the dict, or alter exception state.
use pyo3::{ffi, prelude::*, types::PyDict};
use std::{
    collections::HashMap,
    ffi::c_int,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

type Callback = unsafe extern "C" fn(
    c_int,
    *mut ffi::PyObject,
    *mut ffi::PyObject,
    *mut ffi::PyObject,
) -> c_int;
type Add = unsafe extern "C" fn(Callback) -> c_int;
type Watch = unsafe extern "C" fn(c_int, *mut ffi::PyObject) -> c_int;
struct Api {
    id: c_int,
    watch: Watch,
}
static API: OnceLock<Option<Api>> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);
struct Revision {
    generation: u64,
    revision: AtomicU64,
    alive: AtomicBool,
}
static REVISIONS: OnceLock<Mutex<HashMap<usize, Arc<Revision>>>> = OnceLock::new();
fn revisions() -> &'static Mutex<HashMap<usize, Arc<Revision>>> {
    REVISIONS.get_or_init(Default::default)
}
unsafe extern "C" fn modified(
    event: c_int,
    dict: *mut ffi::PyObject,
    _key: *mut ffi::PyObject,
    _new_value: *mut ffi::PyObject,
) -> c_int {
    let mut entries = revisions().lock().unwrap_or_else(|e| e.into_inner());
    // PyDict_EVENT_DEALLOCATED is the sixth documented event (3.12+).
    if event == 5 {
        if let Some(revision) = entries.remove(&(dict as usize)) {
            revision.alive.store(false, Ordering::Release);
        }
    } else if let Some(revision) = entries.get(&(dict as usize)) {
        revision.revision.fetch_add(1, Ordering::Release);
    }
    0
}
fn api(py: Python<'_>) -> Option<&'static Api> {
    API.get_or_init(|| {
        let library = super::type_watch::process_library()?;
        // Optional documented functions, not a dependency on dict layout or
        // unstable struct fields. The abi3 extension runs with the GIL held.
        unsafe {
            let add = *library.get::<Add>(b"PyDict_AddWatcher\0").ok()?;
            let watch = *library.get::<Watch>(b"PyDict_Watch\0").ok()?;
            let id = add(modified);
            if id < 0 {
                drop(PyErr::fetch(py));
                return None;
            }
            Some(Api { id, watch })
        }
    })
    .as_ref()
}
/// Namespace optimizations must not claim the optional watcher during import.
/// An operation needing dictionary revisions initializes it explicitly first.
pub(super) fn initialized() -> bool {
    API.get().is_some_and(Option::is_some)
}

/// A lifetime-unique dictionary id and its current mutation event count.
/// The token is metadata only: callbacks happen BEFORE the corresponding
/// mutation. Consumers must respect the watch API's prohibition on executing
/// Python from watcher callbacks, and prove every dependency before caching.
pub(super) fn revision(object: &Bound<'_, PyAny>) -> Option<(u64, u64)> {
    object.cast::<PyDict>().ok()?;
    api(object.py())?;
    let prior = revisions()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&(object.as_ptr() as usize))
        .map(|state| (state.generation, state.revision.load(Ordering::Acquire)));
    if prior.is_some() {
        return prior;
    }
    let ticket = ticket(object)?;
    Some((ticket.state.generation, ticket.revision))
}

/// Lifetime-safe revision proof for hot metadata checks. Contains no Python
/// reference or dict contents. Deallocation invalidates even a retained ticket.
#[derive(Clone)]
pub(super) struct Ticket {
    pointer: usize,
    state: Arc<Revision>,
    revision: u64,
}
impl Ticket {
    pub(super) fn matches(&self, object: &Bound<'_, PyAny>) -> bool {
        self.matches_pointer(object.as_ptr())
    }
    pub(super) fn matches_pointer(&self, pointer: *mut ffi::PyObject) -> bool {
        self.pointer == pointer as usize && self.unchanged()
    }

    pub(super) fn unchanged(&self) -> bool {
        self.state.alive.load(Ordering::Acquire)
            && self.state.revision.load(Ordering::Acquire) == self.revision
    }
}
pub(super) fn ticket(object: &Bound<'_, PyAny>) -> Option<Ticket> {
    let dict = object.cast::<PyDict>().ok()?;
    let py = object.py();
    let api = api(py)?;
    let pointer = dict.as_ptr() as usize;
    let prior = revisions()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&pointer)
        .cloned();
    let state = if let Some(state) = prior {
        state
    } else {
        // The caller pins this dict; never enter CPython with the map locked.
        if unsafe { (api.watch)(api.id, dict.as_ptr()) } < 0 {
            drop(PyErr::fetch(py));
            return None;
        }
        let state = Arc::new(Revision {
            generation: NEXT.fetch_add(1, Ordering::Relaxed),
            revision: AtomicU64::new(0),
            alive: AtomicBool::new(true),
        });
        revisions()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(pointer)
            .or_insert(state)
            .clone()
    };
    let revision = state.revision.load(Ordering::Acquire);
    Some(Ticket {
        pointer,
        state,
        revision,
    })
}

/// Locate the owner through the documented traversal slot, never through
/// private dict-view layouts or caller attributes. Exact built-in views only.
pub(super) fn view_revision(object: &Bound<'_, PyAny>) -> Option<(u64, u64)> {
    static ITEMS: pyo3::sync::PyOnceLock<Py<pyo3::types::PyType>> = pyo3::sync::PyOnceLock::new();
    let py = object.py();
    if ITEMS.get(py).is_none() {
        let empty = PyDict::new(py);
        let class = empty
            .call_method0(pyo3::intern!(py, "items"))
            .ok()?
            .get_type()
            .unbind();
        let _ = ITEMS.set(py, class);
    }
    if !object.get_type().is(ITEMS.get(py)?.bind(py)) {
        return None;
    }
    struct Owner {
        pointer: *mut ffi::PyObject,
        valid: bool,
    }
    unsafe extern "C" fn visit(value: *mut ffi::PyObject, data: *mut std::ffi::c_void) -> c_int {
        let owner = unsafe { &mut *(data as *mut Owner) };
        if unsafe { ffi::PyDict_Check(value) } != 0 && owner.pointer.is_null() {
            owner.pointer = value;
        } else {
            owner.valid = false;
        }
        0
    }
    let slot = unsafe { ffi::PyType_GetSlot(object.get_type().as_type_ptr(), ffi::Py_tp_traverse) };
    if slot.is_null() {
        return None;
    }
    let traverse: ffi::traverseproc = unsafe { std::mem::transmute(slot) };
    let mut owner = Owner {
        pointer: std::ptr::null_mut(),
        valid: true,
    };
    let result = unsafe { traverse(object.as_ptr(), visit, (&mut owner as *mut Owner).cast()) };
    if result != 0 || !owner.valid || owner.pointer.is_null() {
        return None;
    }
    // The live exact view pins the visited dictionary throughout this call.
    let dictionary = unsafe { Bound::from_borrowed_ptr(py, owner.pointer) };
    revision(&dictionary)
}
