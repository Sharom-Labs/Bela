//! registry adapter support.

use crate::*;
use pyo3::types::{PyWeakrefMethods, PyWeakrefReference};

/// The SymPy class names whose instances are singletons, as in `sympy.S`:
/// `name` as a static string when it is one.
pub(crate) fn singleton_name(name: &str) -> Option<&'static str> {
    match name {
        "Zero" => Some("Zero"),
        "One" => Some("One"),
        "NegativeOne" => Some("NegativeOne"),
        "Half" => Some("Half"),
        "ComplexInfinity" => Some("ComplexInfinity"),
        "NaN" => Some("NaN"),
        "Infinity" => Some("Infinity"),
        "NegativeInfinity" => Some("NegativeInfinity"),
        "ImaginaryUnit" => Some("ImaginaryUnit"),
        "Pi" => Some("Pi"),
        "Exp1" => Some("Exp1"),
        "EulerGamma" => Some("EulerGamma"),
        "Catalan" => Some("Catalan"),
        "GoldenRatio" => Some("GoldenRatio"),
        "TribonacciConstant" => Some("TribonacciConstant"),
        "BooleanTrue" => Some("BooleanTrue"),
        "BooleanFalse" => Some("BooleanFalse"),
        "EmptySet" => Some("EmptySet"),
        "UniversalSet" => Some("UniversalSet"),
        "Reals" => Some("Reals"),
        "Naturals" => Some("Naturals"),
        "Naturals0" => Some("Naturals0"),
        "Integers" => Some("Integers"),
        "Rationals" => Some("Rationals"),
        "Complexes" => Some("Complexes"),
        "IdentityFunction" => Some("IdentityFunction"),
        _ => None,
    }
}

/// The Python classes registered for SymPy class names, and the singleton
/// instances created so far.
pub(crate) struct Registry {
    pub(crate) classes: std::collections::HashMap<String, Py<PyType>, NameBuildHasher>,
    /// The Python class of each user-defined function, by head id.
    pub(crate) functions:
        std::collections::HashMap<u64, Py<PyType>, bela_core::hash::MixBuildHasher>,
    native_functions:
        std::collections::HashMap<u64, Py<PyWeakrefReference>, bela_core::hash::MixBuildHasher>,
    pub(crate) singletons: std::collections::HashMap<&'static str, Py<PyAny>>,
}

impl Registry {
    pub(crate) fn function(&self, py: Python<'_>, id: u64) -> Option<Py<PyType>> {
        if let Some(cls) = self.functions.get(&id) {
            return Some(cls.clone_ref(py));
        }
        self.native_functions
            .get(&id)?
            .bind(py)
            .upgrade()?
            .cast_into::<PyType>()
            .ok()
            .map(Bound::unbind)
    }
}

pub(crate) fn registered_function(py: Python<'_>, id: u64) -> Option<Py<PyType>> {
    REGISTRY.lock().unwrap().as_ref()?.function(py, id)
}

/// A hasher for the short class names keying the registry, looked up for
/// every object handed to Python (SipHash shows in profiles there).
#[derive(Default)]
pub(crate) struct NameHasher(u64);

impl std::hash::Hasher for NameHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        const K: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut h = self.0;
        let mut words = bytes.chunks_exact(8);
        for w in &mut words {
            let w = u64::from_le_bytes(w.try_into().expect("8 bytes"));
            h = (h.rotate_left(5) ^ w).wrapping_mul(K);
        }
        let mut last = 0u64;
        for (i, b) in words.remainder().iter().enumerate() {
            last |= (*b as u64) << (8 * i);
        }
        self.0 = (h.rotate_left(5) ^ last ^ bytes.len() as u64).wrapping_mul(K);
    }
}

pub(crate) type NameBuildHasher = std::hash::BuildHasherDefault<NameHasher>;

pub(crate) static REGISTRY: std::sync::Mutex<Option<Registry>> = std::sync::Mutex::new(None);

/// Make `cls` the Python class of the expressions `head(...)`.
#[pyfunction]
pub(crate) fn _register_function(head: &PyHead, cls: &Bound<'_, PyType>) -> PyResult<()> {
    let base = cls.py().get_type::<PyExpr>();
    if !cls.is_subclass(&base)? {
        return Err(PyTypeError::new_err(format!(
            "{cls} is not a subclass of Base"
        )));
    }
    let py = cls.py();
    let weak = if head.inner.native_declaration().is_some() {
        Some(PyWeakrefReference::new(cls)?.unbind())
    } else {
        None
    };
    let mut guard = REGISTRY.lock().unwrap();
    let reg = guard
        .as_mut()
        .ok_or_else(|| PyValueError::new_err("classes are not registered yet"))?;
    if let Some(weak) = weak {
        // The SymPy view may use a native head, but the adapter's class
        // cache must not stop that declaration's name from expiring.
        if reg.native_functions.len().is_multiple_of(64) {
            reg.native_functions
                .retain(|_, cls| cls.bind(py).upgrade().is_some());
        }
        reg.native_functions.insert(head.inner.id(), weak);
    } else {
        reg.functions.insert(head.inner.id(), cls.clone().unbind());
    }
    Ok(())
}

/// Register the Python classes for SymPy class names: `{"Add": Add, ...}`.
#[pyfunction]
pub(crate) fn _register(classes: &Bound<'_, PyDict>) -> PyResult<()> {
    let base = classes.py().get_type::<PyExpr>();
    let mut map = std::collections::HashMap::default();
    for (k, v) in classes.iter() {
        let cls = v.cast_into::<PyType>()?;
        if !cls.is_subclass(&base)? {
            return Err(PyTypeError::new_err(format!(
                "{cls} is not a subclass of Base"
            )));
        }
        map.insert(k.extract::<String>()?, cls.unbind());
    }
    wrappers::new_epoch();
    *REGISTRY.lock().unwrap() = Some(Registry {
        classes: map,
        functions: Default::default(),
        native_functions: Default::default(),
        singletons: Default::default(),
    });
    Ok(())
}

/// Register more Python classes for SymPy class names, keeping those
/// registered already.
#[pyfunction]
pub(crate) fn _register_more(classes: &Bound<'_, PyDict>) -> PyResult<()> {
    let base = classes.py().get_type::<PyExpr>();
    let mut guard = REGISTRY.lock().unwrap();
    let reg = guard
        .as_mut()
        .ok_or_else(|| PyValueError::new_err("classes are not registered yet"))?;
    for (k, v) in classes.iter() {
        let cls = v.cast_into::<PyType>()?;
        if !cls.is_subclass(&base)? {
            return Err(PyTypeError::new_err(format!(
                "{cls} is not a subclass of Base"
            )));
        }
        if reg
            .classes
            .insert(k.extract::<String>()?, cls.unbind())
            .is_some()
        {
            wrappers::new_epoch();
        }
    }
    Ok(())
}

/// The loader of the deferred part of `import sympy_bela` (`sympy_bela._deferred`),
/// while it has not run: the classes outside core register themselves only
/// once it runs, so a lookup missing a class runs it first.
static DEFERRED: std::sync::Mutex<Option<Py<PyAny>>> = std::sync::Mutex::new(None);
static DEFERRED_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `_set_deferred_loader(loader)`: the callable loading the rest of
/// `import sympy_bela` (None once it has run).
#[pyfunction]
pub(crate) fn _set_deferred_loader(loader: Option<Py<PyAny>>) {
    let pending = loader.is_some();
    let old = std::mem::replace(&mut *DEFERRED.lock().unwrap(), loader);
    DEFERRED_PENDING.store(pending, std::sync::atomic::Ordering::SeqCst);
    drop(old);
}

/// The Python thread identifier of the thread loading the rest of
/// `import sympy_bela` (0 when none is).
static DEFERRED_LOADING: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `_set_deferred_loading(thread)`: the thread now loading the rest of
/// `import sympy_bela` (0 once done).
#[pyfunction]
pub(crate) fn _set_deferred_loading(thread: u64) {
    DEFERRED_LOADING.store(thread, std::sync::atomic::Ordering::SeqCst);
}

fn this_thread() -> u64 {
    // SAFETY: called with the GIL held (every caller has a `Python` token).
    unsafe { pyo3::ffi::PyThread_get_thread_ident() as u64 }
}

/// Load the rest of `import sympy_bela` if it is still pending (or wait for the
/// thread loading it): true when it was loaded, so a registry lookup that
/// missed is to be retried. The loading thread itself gets false at once:
/// it sees the partial state an eager import shows.
pub(crate) fn load_deferred(py: Python<'_>) -> PyResult<bool> {
    if !DEFERRED_PENDING.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(false);
    }
    let loading = DEFERRED_LOADING.load(std::sync::atomic::Ordering::Relaxed);
    if loading != 0 && loading == this_thread() {
        return Ok(false);
    }
    call_deferred_loader(py)
}

/// Wait while another thread loads the rest of `import sympy_bela`: no class
/// lookup sees the registry while it is partly filled. A single atomic
/// load when no load is running. Called with no Rust lock held.
pub(crate) fn await_deferred(py: Python<'_>) -> PyResult<()> {
    let loading = DEFERRED_LOADING.load(std::sync::atomic::Ordering::Relaxed);
    if loading != 0 && loading != this_thread() {
        call_deferred_loader(py)?;
    }
    Ok(())
}

fn call_deferred_loader(py: Python<'_>) -> PyResult<bool> {
    // Clone the loader out: never call Python holding this mutex.
    let loader = DEFERRED.lock().unwrap().as_ref().map(|l| l.clone_ref(py));
    match loader {
        Some(loader) => loader.call0(py)?.is_truthy(py),
        None => Ok(false),
    }
}

/// `_registry_snapshot()`: the registered classes by name, the classes of
/// registered function heads and the names of the singletons made so far
/// (for the tests comparing deferred and immediate imports).
#[pyfunction]
pub(crate) fn _registry_snapshot(
    py: Python<'_>,
) -> PyResult<(Bound<'_, PyDict>, Vec<Py<PyType>>, Vec<&'static str>)> {
    let classes = PyDict::new(py);
    let guard = REGISTRY.lock().unwrap();
    let Some(reg) = guard.as_ref() else {
        return Ok((classes, vec![], vec![]));
    };
    for (k, v) in &reg.classes {
        classes.set_item(k, v.bind(py))?;
    }
    let functions = reg
        .functions
        .values()
        .map(|c| c.clone_ref(py))
        .chain(reg.native_functions.values().filter_map(|reference| {
            reference
                .bind(py)
                .upgrade()?
                .cast_into::<PyType>()
                .ok()
                .map(Bound::unbind)
        }))
        .collect();
    let singletons = reg.singletons.keys().copied().collect();
    Ok((classes, functions, singletons))
}

/// A constant or special value by its SymPy name: `zoo`, `nan`, `oo`, `-oo`,
/// `I`, `pi` or `E`.
#[pyfunction]
pub(crate) fn special<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let s = Special::from_name(name)
        .ok_or_else(|| PyValueError::new_err(format!("unknown special value {name:?}")))?;
    take_callback_error()?;
    // Constructors still execute normally. Once their native value is boxed,
    // reuse Out's existing singleton entry instead of re-interning the same
    // leaf and rediscovering its Python class. No additional owning cache.
    let value = REGISTRY.lock().unwrap().as_ref().and_then(|reg| {
        reg.singletons
            .get(s.class_name())
            .map(|obj| obj.clone_ref(py))
    });
    if let Some(value) = value {
        let obj = value.into_bound(py);
        if let Ok(wrapper) = obj.cast::<PyExpr>()
            && let Some(current) = wrappers::cached(py, &wrapper.get().inner)
        {
            return Ok(current);
        }
        return Ok(obj);
    }
    Out(ctx().special(s)).into_pyobject(py)
}
