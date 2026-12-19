//! Canonical class identity, registered while shared methods are installed.
//! Only table or class-spec owners are retained; later subclass installations cannot replace
//! their base class. This is metadata, not operation argument handling.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};
static CLASSES: pyo3::sync::PyOnceLock<Py<PyDict>> = pyo3::sync::PyOnceLock::new();
static CLASS_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Invalidate compiled identity proofs when canonical registrations change.
pub(super) fn epoch() -> u64 {
    CLASS_EPOCH.load(std::sync::atomic::Ordering::Acquire)
}

#[derive(Default)]
struct NativeTypes {
    epoch: u64,
    entries: Vec<(&'static bela_native::object::class::ClassSpec, Py<PyType>)>,
    exact: hashbrown::HashMap<usize, &'static bela_native::object::class::ClassSpec>,
    // Only interpreter-owned builtin types with immutable hierarchies. User
    // subclasses still inspect their current MRO on every lookup.
    closed: hashbrown::HashMap<usize, Option<&'static bela_native::object::class::ClassSpec>>,
}

/// A registry index, not a type-classification cache: subtype checks still
/// inspect the current hierarchy on every call. Avoid encoding and hashing
/// every qualified class name for every retained operand.
pub(super) fn native_spec(
    ty: &Bound<'_, PyType>,
) -> PyResult<Option<&'static bela_native::object::class::ClassSpec>> {
    use std::sync::atomic::Ordering;
    static TYPES: pyo3::sync::PyOnceLock<std::sync::Mutex<NativeTypes>> =
        pyo3::sync::PyOnceLock::new();
    let py = ty.py();
    let cache = TYPES.get_or_init(py, || std::sync::Mutex::new(NativeTypes::default()));
    let epoch = CLASS_EPOCH.load(Ordering::Acquire);
    let stale = {
        let cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.epoch == epoch {
            let key = ty.as_ptr() as usize;
            if let Some(spec) = cache.exact.get(&key) {
                return Ok(Some(*spec));
            }
            if let Some(spec) = cache.closed.get(&key) {
                return Ok(*spec);
            }
            false
        } else {
            true
        }
    };
    if stale {
        let mut entries = Vec::new();
        let mut exact = hashbrown::HashMap::new();
        for spec in bela_native::object::class::all() {
            if let Some(class) = get(py, spec.key)? {
                if let Ok(class) = class.cast_into::<PyType>() {
                    exact.entry(class.as_ptr() as usize).or_insert(spec);
                    entries.push((spec, class.unbind()));
                }
            }
        }
        let mut closed = hashbrown::HashMap::new();
        for builtin in [
            py.get_type::<pyo3::types::PyBool>(),
            py.get_type::<pyo3::types::PyInt>(),
            py.get_type::<pyo3::types::PyFloat>(),
            py.get_type::<pyo3::types::PyString>(),
            py.get_type::<pyo3::types::PyBytes>(),
            py.get_type::<pyo3::types::PyTuple>(),
            py.None().bind(py).get_type(),
        ] {
            let mut best: Option<(&'static bela_native::object::class::ClassSpec, &Py<PyType>)> =
                None;
            for (spec, class) in &entries {
                let subtype = |a: &Bound<'_, PyType>, b: &Bound<'_, PyType>| unsafe {
                    pyo3::ffi::PyType_IsSubtype(a.as_type_ptr(), b.as_type_ptr()) != 0
                };
                if subtype(&builtin, class.bind(py))
                    && !best
                        .as_ref()
                        .is_some_and(|(_, prior)| subtype(prior.bind(py), class.bind(py)))
                {
                    best = Some((spec, class));
                }
            }
            closed.insert(builtin.as_ptr() as usize, best.map(|(spec, _)| spec));
        }
        let previous = {
            let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(
                &mut *cache,
                NativeTypes {
                    epoch,
                    entries,
                    exact,
                    closed,
                },
            )
        };
        // Release metadata references outside the registry lock.
        drop(previous);
        if CLASS_EPOCH.load(Ordering::Acquire) != epoch {
            return native_spec(ty);
        }
    }
    {
        let cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        let key = ty.as_ptr() as usize;
        if let Some(spec) = cache.exact.get(&key) {
            return Ok(Some(*spec));
        }
        if let Some(spec) = cache.closed.get(&key) {
            return Ok(*spec);
        }
    }
    // Ask type's own immutable descriptor, never ty.__mro__: a metaclass
    // may override that spelling. The descriptor reads the same live C3
    // tuple as PyType_IsSubtype without running caller code.
    static MRO: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    let getter = MRO.get_or_try_init(py, || -> PyResult<Py<PyAny>> {
        Ok(py
            .get_type::<PyType>()
            .getattr("__dict__")?
            .get_item("__mro__")?
            .getattr("__get__")?
            .unbind())
    })?;
    let mro = getter.bind(py).call1((ty,))?;
    let mro = mro.cast::<pyo3::types::PyTuple>()?;
    let ancestors: std::collections::HashSet<usize> =
        mro.iter().map(|base| base.as_ptr() as usize).collect();
    let cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    if cache.epoch != CLASS_EPOCH.load(Ordering::Acquire) {
        drop(cache);
        return native_spec(ty);
    }
    // Most operands are not views. One indexed test per ancestor avoids
    // hundreds of unrelated subtype walks for every closed scalar codec.
    if !ancestors.iter().any(|base| cache.exact.contains_key(base)) {
        return Ok(None);
    }
    let mut best: Option<(&'static bela_native::object::class::ClassSpec, &Py<PyType>)> = None;
    for (spec, class) in &cache.entries {
        let subtype = |a: &Bound<'_, PyType>, b: &Bound<'_, PyType>| unsafe {
            pyo3::ffi::PyType_IsSubtype(a.as_type_ptr(), b.as_type_ptr()) != 0
        };
        if ancestors.contains(&(class.as_ptr() as usize))
            && !best
                .as_ref()
                .is_some_and(|(_, prior)| subtype(prior.bind(py), class.bind(py)))
        {
            best = Some((spec, class));
        }
    }
    Ok(best.map(|(spec, _)| spec))
}
fn classes(py: Python<'_>) -> &Bound<'_, PyDict> {
    CLASSES
        .get_or_init(py, || PyDict::new(py).unbind())
        .bind(py)
}
pub(super) fn register(class: &Bound<'_, PyType>, name: &str) -> PyResult<()> {
    let has_methods = bela_native::methods_of(name).next().is_some();
    if !has_methods && !bela_native::object::class::all().any(|spec| spec.name == name) {
        return Ok(());
    }
    let py = class.py();
    let classes = classes(py);
    if classes.contains(name)? {
        return Ok(());
    }
    let label = class
        .getattr(pyo3::intern!(py, "__name__"))?
        .extract::<String>()?;
    let module = class
        .getattr(pyo3::intern!(py, "__module__"))?
        .extract::<String>()?;
    let qualified = format!(
        "{}.{}",
        module
            .strip_prefix("sympy_bela.")
            .map(|m| format!("sympy.{m}"))
            .unwrap_or_else(|| module.clone()),
        label
    );
    // A class with no methods (`BosonicBasis`) still has a canonical view
    // for its natively constructed instances: its ClassSpec, not a
    // coincidentally matching leaf name, proves ownership.
    // A class keyed by its own module (`sympy_bela._probes.X`, no SymPy module).
    let literal = format!("{module}.{label}");
    let owns =
        |key: &str| bela_native::object::class::spec(key).is_some_and(|spec| spec.name == name);
    if !has_methods && !owns(&qualified) && !owns(&literal) {
        return Ok(());
    }
    // A table namespace need not equal the display name: unrelated source
    // classes can share a leaf name. Only the qualified table owner may bind.
    if label != name
        && !bela_native::methods_of(name).any(|op| {
            op.sympy
                .rsplit_once('.')
                .is_some_and(|(owner, _)| owner == qualified)
        })
    {
        return Ok(());
    }
    if let Some(bela_core::raw::FunctionRef::Head(head)) =
        bela_native::function_classes::known(name)
    {
        // Canonical native classes keep native default behavior. Registering
        // a user subclass never replaces this class/head association.
        let head = Bound::new(py, crate::PyHead { inner: head })?;
        py.get_type::<PyType>()
            .getattr("__setattr__")?
            .call1((class, "_head", &head))?;
        crate::_register_function(head.get(), class)?;
    }
    if let Some(spec) = bela_native::object::class::spec(&qualified)
        .or_else(|| bela_native::object::class::spec(&literal))
    {
        bind_hash(class, spec)?;
    }
    classes.set_item(name, class)?;
    if let Some(module) = module.strip_prefix("sympy_bela.") {
        classes.set_item(format!("sympy.{module}.{label}"), class)?;
    }
    if owns(&literal) {
        classes.set_item(literal, class)?;
    }
    CLASS_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Release);
    Ok(())
}
/// A genuine type published by a canonical native class's metadata bridge.
/// Its source file may differ from SymPy's public module (split frontends).
pub(crate) fn capture(
    class: &Bound<'_, PyType>,
    spec: &'static bela_native::object::class::ClassSpec,
) -> PyResult<()> {
    let registry = classes(class.py());
    if registry
        .get_item(spec.key)?
        .is_some_and(|previous| previous.is(class))
    {
        return Ok(());
    }
    bind_hash(class, spec)?;
    registry.set_item(spec.key, class)?;
    CLASS_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Release);
    Ok(())
}

fn bind_hash(
    class: &Bound<'_, PyType>,
    spec: &'static bela_native::object::class::ClassSpec,
) -> PyResult<()> {
    let py = class.py();
    // Only the builtin type-identity hash; no caller metaclass callback.
    let slot = |meta: &Bound<'_, PyType>| unsafe {
        pyo3::ffi::PyType_GetSlot(meta.as_type_ptr(), pyo3::ffi::Py_tp_hash)
    };
    let default = slot(&py.get_type::<PyType>());
    if !default.is_null() && slot(&class.get_type()) == default {
        spec.identity().bind_runtime_hash(class.hash()? as i64);
    }
    Ok(())
}

pub(super) fn get<'py>(py: Python<'py>, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
    classes(py).get_item(super::host::attribute_name(py, name))
}
