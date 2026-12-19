//! Python side of the generic object model (contracts A2–A4 of
//! `docs/design/general-capabilities.md`): real CPython lists and dicts as
//! Hosted stores, export of native components, and the runtime lease.
//! Binding glue only: every rule lives in `bela_native::object`.
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use bela_native::object::class::ClassSpec;
use bela_native::object::{dict, export, list};
use bela_native::{NativeError, Result, Value};

use super::host::py_err;
use super::{PyHost, class_identity, classes, convert, to_value};

mod hosted;
use hosted::{BuiltinPart, HostedList, HostedMap, HostedSet};
mod builder;
mod function_views;
pub(super) use builder::Builder;
use builder::{default_dict, ordered_dict};
mod views;
use views::{HostedClass, HostedView};

// ---- Runtime lease (A4.2) -------------------------------------------------

static OPEN: AtomicBool = AtomicBool::new(true);
static INFLIGHT: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Leases this thread holds: a nested operation inside an admitted one
    /// is always admitted, so a running operation finishes during a drain.
    static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn unavailable() -> NativeError {
    bela_core::Error::Runtime("Python runtime unavailable".into()).into()
}

/// Run one whole runtime operation under the lease (contract A4.2).
fn leased<T>(f: impl FnOnce(Python<'_>) -> PyResult<T>) -> Result<T> {
    let nested = DEPTH.with(|d| d.get()) > 0;
    INFLIGHT.fetch_add(1, Ordering::SeqCst);
    DEPTH.with(|d| d.set(d.get() + 1));
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            DEPTH.with(|d| d.set(d.get() - 1));
            INFLIGHT.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let _leave = Leave;
    if !nested && !OPEN.load(Ordering::SeqCst) {
        return Err(unavailable());
    }
    crate::host_attach(|py| f(py).map_err(py_err))
}

/// `atexit` hook: close admissions, then drain the other threads'
/// in-flight operations with the GIL released (they may be waiting for
/// it), before the interpreter finalizes. Leases this thread holds itself
/// are not waited for.
#[pyfunction]
fn _object_runtime_close(py: Python<'_>) {
    OPEN.store(false, Ordering::SeqCst);
    let own = DEPTH.with(|d| d.get());
    py.detach(|| {
        while INFLIGHT.load(Ordering::SeqCst) > own {
            std::thread::yield_now();
        }
    });
}

/// A strong reference that is never decremented after shutdown.
#[derive(Debug)]
struct Pinned(ManuallyDrop<Py<PyAny>>);
impl Pinned {
    fn bind<'py>(&self, py: Python<'py>) -> Bound<'py, PyAny> {
        self.0.bind(py).clone()
    }
}
impl Drop for Pinned {
    fn drop(&mut self) {
        // SAFETY: taken exactly once, here.
        let object = unsafe { ManuallyDrop::take(&mut self.0) };
        if !OPEN.load(Ordering::SeqCst) {
            // Closed lease: leak rather than touch a finalizing interpreter.
            std::mem::forget(object);
            return;
        }
        let mut object = Some(object);
        let _ = leased(|py| {
            drop(object.take().map(|o| o.into_bound(py)));
            Ok(())
        });
        if let Some(object) = object {
            std::mem::forget(object);
        }
    }
}

fn py_value(py: Python<'_>, v: Value) -> PyResult<Bound<'_, PyAny>> {
    super::value_to_py(py, v, None)
}

fn raw(o: Bound<'_, PyAny>) -> Value {
    super::free_groups::raw(o)
}

/// A runtime iterator advanced under the lease, its items handed to native
/// callers as engine values.
fn runtime_iterator(iterator: Bound<'_, PyAny>) -> Value {
    // Registered as the runtime's own iterator: exported as itself, and
    // never copied natively (contract A3.4).
    let object = raw(iterator.clone());
    let pinned = Pinned(ManuallyDrop::new(iterator.unbind()));
    bela_native::object::generator::runtime(object, move || {
        leased(|py| {
            let it = pinned.bind(py);
            match it.call_method0("__next__") {
                Ok(item) => out(item).map(Some),
                Err(e) if e.is_instance_of::<pyo3::exceptions::PyStopIteration>(py) => Ok(None),
                Err(e) => Err(e),
            }
        })
    })
}

// ---- Adoption (A2.5, A3.2) ---------------------------------------------------

type Registry = std::collections::HashMap<usize, bela_native::shared::WeakObject>;

/// Python object address -> weak engine handle. A live handle pins its
/// Python object, so while an entry upgrades its address cannot have been
/// reused: upgrade success means the handle retains this very object. The
/// registry lock is a leaf: nothing locks an engine node while holding it.
fn registry() -> &'static std::sync::Mutex<Registry> {
    static REGISTRY: std::sync::OnceLock<std::sync::Mutex<Registry>> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(Default::default)
}

fn register_handle(address: usize, handle: &bela_native::shared::SharedObject) {
    let mut registry = registry().lock().unwrap_or_else(|e| e.into_inner());
    if registry.len() % 256 == 255 {
        registry.retain(|_, w| w.is_alive());
    }
    registry.insert(address, handle.downgrade());
}

/// The native class spec a Python object is an instance of: the most
/// derived registered class its type derives from (type-object checks only;
/// no user `__instancecheck__`, `__getattribute__` or metaclass hook runs).
fn native_spec(object: &Bound<'_, PyAny>) -> PyResult<Option<&'static ClassSpec>> {
    native_class_spec(&object.get_type())
}

/// The registered native family of a retained class operand, including subclasses.
pub(super) fn native_class_spec(
    ty: &Bound<'_, pyo3::types::PyType>,
) -> PyResult<Option<&'static ClassSpec>> {
    super::classes::native_spec(ty)
}

/// The engine handle for a Python list, dict, OrderedDict or native-class
/// instance: the same handle for the same live object (canonical publish
/// under the registry lock; no Python code runs under it). None for any
/// other object.
pub(crate) fn adopt(
    object: &Bound<'_, PyAny>,
) -> PyResult<Option<bela_native::shared::SharedObject>> {
    let address = object.as_ptr() as usize;
    // A live registration answers first, before any classification: its
    // handle pins this very object, so the address cannot have been reused.
    if let Some(handle) = registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&address)
        .and_then(|w| w.upgrade())
    {
        return Ok(Some(handle));
    }
    // The genuine OrderedDict type captured at import, not the current
    // (rebindable) `collections.OrderedDict`.
    let ordered = ordered_dict(object.py())?;
    let defaults = default_dict(object.py())?;
    let make: Box<dyn FnOnce() -> bela_native::shared::SharedObject> =
        if object.is_exact_instance_of::<PyList>() {
            let pinned = Pinned(ManuallyDrop::new(object.clone().unbind()));
            Box::new(move || list::hosted(Arc::new(HostedList(pinned))).object())
        } else if object.is_exact_instance_of::<PyDict>()
            || object.get_type().is(&ordered)
            || object.get_type().is(&defaults)
        {
            let flavor = if object.is_exact_instance_of::<PyDict>() {
                dict::Flavor::Dict
            } else if object.get_type().is(&defaults) {
                dict::Flavor::DefaultDict
            } else {
                dict::Flavor::OrderedDict
            };
            let pinned = Pinned(ManuallyDrop::new(object.clone().unbind()));
            Box::new(move || dict::hosted(flavor, Arc::new(HostedMap(pinned))).object())
        } else if object.is_exact_instance_of::<pyo3::types::PySet>()
            || object.is_exact_instance_of::<pyo3::types::PyFrozenSet>()
        {
            let flavor = if object.is_exact_instance_of::<pyo3::types::PySet>() {
                bela_native::object::set::Flavor::Set
            } else {
                bela_native::object::set::Flavor::FrozenSet
            };
            let pinned = Pinned(ManuallyDrop::new(object.clone().unbind()));
            Box::new(move || {
                bela_native::object::set::hosted(flavor, Arc::new(HostedSet(pinned))).object()
            })
        } else if let Some(spec) = native_spec(object)? {
            let pinned = Pinned(ManuallyDrop::new(object.clone().unbind()));
            Box::new(move || {
                bela_native::object::instance::hosted(spec, Arc::new(HostedView(pinned))).object()
            })
        } else {
            return Ok(None);
        };
    let mut registry = registry().lock().unwrap_or_else(|e| e.into_inner());
    if registry.len() % 256 == 255 {
        registry.retain(|_, w| w.is_alive());
    }
    if let Some(handle) = registry.get(&address).and_then(|w| w.upgrade()) {
        return Ok(Some(handle));
    }
    let handle = make();
    registry.insert(address, handle.downgrade());
    Ok(Some(handle))
}

/// Adoption for native-class views only (the generic extraction path).
pub(super) fn adopt_view(
    object: &Bound<'_, PyAny>,
) -> PyResult<Option<bela_native::shared::SharedObject>> {
    match native_spec(object)? {
        None => Ok(None),
        // A Basic-backed view extracts as its expression where generic
        // conversion wants a value (its existing behaviour); it adopts as
        // an instance only where identity is asked for (`adopt`).
        Some(spec)
            if matches!(
                bela_native::object::class::layout(spec),
                bela_native::object::class::Layout::BasicBacked
                    | bela_native::object::class::Layout::BasicSlots { .. }
            ) =>
        {
            Ok(None)
        }
        Some(_) => adopt(object),
    }
}

/// Normalize a leased operation's result for its native caller. Returning a
/// raw Python view would strand the remaining native caller outside that
/// view's protocol; adopted handles carry their owning runtime with them.
pub(super) fn native_result(py: Python<'_>, value: Value) -> PyResult<Value> {
    match value {
        Value::Foreign(_) => match super::convert::foreign(py, &value) {
            Some(object) => out(object),
            None => Ok(value),
        },
        Value::Tuple(items) => items
            .into_iter()
            .map(|v| native_result(py, v))
            .collect::<PyResult<Vec<_>>>()
            .map(Value::Tuple),
        Value::List(items) => items
            .into_iter()
            .map(|v| native_result(py, v))
            .collect::<PyResult<Vec<_>>>()
            .map(Value::List),
        other => Ok(other),
    }
}

// A runtime callable is a protocol carrier, not a parallel public class.
// Its HostedView invokes and exports the exact captured runtime object.
static RUNTIME_CALLABLE: ClassSpec = ClassSpec {
    key: "builtins.method",
    name: "method",
    module: "builtins",
    properties: &[],
    methods: &[],
};

/// An engine value for a runtime result handed to a native caller.
fn out(object: Bound<'_, PyAny>) -> PyResult<Value> {
    // A domain read from a hosted matrix is data, not a bound method.
    // Use the same exact ZZ/QQ codec as ordinary argument conversion.
    if let Some(domain) = crate::polys::domains::plain_dom(&object) {
        return Ok(Value::Domain(domain));
    }
    if let Some(handle) = adopt(&object)? {
        return Ok(Value::Shared(handle));
    }
    if let Ok(items) = object.cast_exact::<pyo3::types::PyTuple>() {
        return items
            .iter()
            .map(out)
            .collect::<PyResult<Vec<_>>>()
            .map(Value::Tuple);
    }
    if object.is_callable() {
        let pinned = Pinned(ManuallyDrop::new(object.clone().unbind()));
        let owner =
            bela_native::object::instance::hosted(&RUNTIME_CALLABLE, Arc::new(HostedView(pinned)))
                .object();
        register_handle(object.as_ptr() as usize, &owner);
        return Ok(Value::Shared(owner));
    }
    // A builtin dict view handed to a native caller (which has no runtime
    // to iterate it with) comes as a snapshot of its items, each the
    // runtime's own object (or its adopted handle).
    let py = object.py();
    // Interpreter-owned builtin type facts, never runtime payloads. Do not
    // compile an expression (or call a metaclass's equality) per result.
    static VIEWS: pyo3::sync::PyOnceLock<[Py<pyo3::types::PyType>; 3]> =
        pyo3::sync::PyOnceLock::new();
    if VIEWS.get(py).is_none() {
        // Allocate outside initialization synchronization: even an allocation
        // can collect objects whose finalizers reenter this transport.
        let empty = pyo3::types::PyDict::new(py);
        let candidate = [
            empty.call_method0("keys")?.get_type().unbind(),
            empty.call_method0("values")?.get_type().unbind(),
            empty.call_method0("items")?.get_type().unbind(),
        ];
        let _ = VIEWS.set(py, candidate);
    }
    let views = VIEWS.get(py).expect("builtin view types prepared");
    if views.iter().any(|view| object.get_type().is(view.bind(py))) {
        let items = object
            .try_iter()?
            .map(|item| {
                let item = item?;
                if let Ok(pair) = item.cast::<pyo3::types::PyTuple>()
                    && pair.len() == 2
                {
                    return Ok(Value::Tuple(vec![
                        out(pair.get_item(0)?)?,
                        out(pair.get_item(1)?)?,
                    ]));
                }
                out(item)
            })
            .collect::<PyResult<Vec<_>>>()?;
        return Ok(Value::List(items));
    }
    super::to_value(&object)
}

/// Make the installed Python class `cls` the namespace authority of its
/// native class (the `ClassSpec` with its qualified SymPy name).
pub(super) fn install_class_view(cls: &Bound<'_, pyo3::types::PyType>, name: &str) -> PyResult<()> {
    let py = cls.py();
    let module = cls
        .getattr(pyo3::intern!(py, "__module__"))?
        .extract::<String>()?;
    let label = cls
        .getattr(pyo3::intern!(py, "__name__"))?
        .extract::<String>()?;
    let module = module
        .strip_prefix("sympy_bela.")
        .map(|m| format!("sympy.{m}"))
        .unwrap_or(module);
    if let Some(spec) = bela_native::object::class::spec(&format!("{module}.{label}"))
        && (spec.name == name
            || bela_native::methods_of(name).any(|op| {
                op.sympy
                    .rsplit_once('.')
                    .is_some_and(|(owner, _)| owner == spec.key)
            }))
        && bela_native::object::class::class_view(spec).is_none()
    {
        let class = Pinned(std::mem::ManuallyDrop::new(cls.clone().into_any().unbind()));
        bela_native::object::class::set_class_view(spec, std::sync::Arc::new(HostedClass(class)));
    }
    Ok(())
}

/// The Python object of an engine list, dict or instance: its Hosted
/// object, after exporting its native component if needed.
pub(super) fn object<'py>(
    py: Python<'py>,
    shared: &bela_native::shared::SharedObject,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let value = Value::Shared(shared.clone());
    if let Some(state) = bela_native::object::instance::of(&value)
        && let Some(view) =
            bela_native::object::instance::view(&state).map_err(|e| super::error(py, e))?
    {
        let object = view.object().map_err(|e| super::error(py, e))?;
        return Ok(super::convert::foreign(py, &object));
    }
    // Local native functions export as real Python functions. Their captures
    // are Python closure cells, visible to cyclic GC; no
    // hidden Rust-to-Python owning edge remains after publication.
    if bela_native::object::callable::is_function(&value)
        && let Some(view) = function_views::get(py, shared)?
    {
        return Ok(Some(view));
    }
    if let Some(function) = bela_native::object::callable::function_of(&value) {
        let operation = py.import("sympy_bela._sympy_bela")?.call_method1(
            "_native_function",
            (function.op.name, py.import("sympy_bela._runtime")?),
        )?;
        let mut self_captures = Vec::new();
        let captures = match function.captures {
            Value::Tuple(mut values) => {
                for (index, value) in values.iter_mut().enumerate() {
                    if matches!(value, Value::Builtin("object::callable::self_capture")) {
                        self_captures.push(index);
                        *value = Value::None;
                    }
                }
                Value::Tuple(values)
            }
            value => value,
        };
        let captures = super::value_to_py(py, captures, None)?;
        let defaults = function
            .defaults
            .into_iter()
            .map(|v| super::value_to_py(py, v, None))
            .collect::<PyResult<Vec<_>>>()?;
        // Exporting captures can publish this function as part of their cyclic
        // component. Reuse that projection rather than create a second view.
        if let Some(view) = function_views::get(py, shared)? {
            return Ok(Some(view));
        }
        let names = function.op.params[1..]
            .iter()
            .map(|p| match p.kind {
                bela_native::op::Kind::VarArgs => format!("*{}", p.name),
                bela_native::op::Kind::VarKwargs => format!("**{}", p.name),
                _ => p.name.to_owned(),
            })
            .collect::<Vec<_>>();
        let module = crate::naming::sympy_module_path(&function.module);
        let view = py.import("sympy_bela._native_closures")?.call_method1(
            "bind",
            (
                operation,
                captures,
                names,
                defaults,
                function.name,
                function.qualname,
                module,
                function.capture_names,
                self_captures,
                function.op.cell_captures,
            ),
        )?;
        if let Some(doc) = function.op.source_doc {
            view.setattr("__doc__", doc)?;
        }
        function_views::insert(py, shared, &view)?;
        return Ok(Some(view));
    }
    // `operator.attrgetter(*names)`: the runtime's own getter (G23).
    if let Some(names) = bela_native::object::attrgetter::attrgetter_of(&value) {
        let names: Vec<&str> = names.iter().map(|n| &**n).collect();
        let args = pyo3::types::PyTuple::new(py, names)?;
        return py
            .import("operator")?
            .getattr("attrgetter")?
            .call1(args)
            .map(Some);
    }
    // A native bound method: the runtime's own bound method of the
    // exported receiver (or of the class, for a classmethod).
    // The captured operation is bound to the exported receiver directly
    // (no new attribute lookup, which a later replacement could change).
    if let Some((receiver, op)) = bela_native::object::callable::of(&value) {
        if let Some(view) = function_views::get(py, shared)? {
            return Ok(Some(view));
        }
        let receiver = super::value_to_py(py, receiver, None)?;
        if let Some(view) = function_views::get(py, shared)? {
            return Ok(Some(view));
        }
        let function = super::method::captured_function(py, super::index_of(op.name)?, &receiver)?;
        if op.staticmethod {
            return Ok(Some(function.into_any()));
        }
        // Mechanical binding, never a replaceable descriptor __get__ or a
        // module-level MethodType/classmethod factory on a private receiver.
        let view = super::method::bind_capture(py, &function, &receiver)?;
        function_views::insert(py, shared, &view)?;
        return Ok(Some(view));
    }
    if let Some((d, kind)) = bela_native::object::iter::view_of(&value) {
        let Some(owner) = object(py, &d.object())? else {
            return Ok(None);
        };
        let method = match kind {
            bela_native::object::iter::Kind::Keys => "keys",
            bela_native::object::iter::Kind::Values => "values",
            bela_native::object::iter::Kind::Items => "items",
        };
        return owner.call_method0(method).map(Some);
    }
    if dict::of(&value).is_none()
        && list::of(&value).is_none()
        && bela_native::object::set::of(&value).is_none()
        && bela_native::object::instance::of(&value).is_none()
    {
        return Ok(None);
    }
    let host = super::host::PyHost::new(py);
    let c = bela_native::Ctx::new(bela_core::Context::global(), &host);
    let exported = export::export(&c, &value).map_err(|e| super::error(py, e))?;
    Ok(super::convert::foreign(py, &exported))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    ordered_dict(m.py())?;
    let close = wrap_pyfunction!(_object_runtime_close, m)?;
    m.py()
        .import("atexit")?
        .call_method1("register", (close,))?;
    Ok(())
}

/// Shallow mechanical codecs: mutable children stay adopted handles, so cycles
/// and depth limits are handled by the engine's ordinary argument traversal.
fn data_value(object: &Bound<'_, PyAny>, depth: usize) -> PyResult<Value> {
    if depth >= 256 {
        return Err(pyo3::exceptions::PyRecursionError::new_err(
            "maximum recursion depth exceeded",
        ));
    }
    if let Ok(tuple) = object.cast_exact::<pyo3::types::PyTuple>() {
        return Ok(Value::Tuple(
            tuple
                .iter()
                .map(|item| data_value(&item, depth + 1))
                .collect::<PyResult<_>>()?,
        ));
    }
    out(object.clone())
}
