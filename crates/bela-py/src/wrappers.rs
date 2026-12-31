//! The Python objects of native nodes: `Out`, which converts a node to an
//! instance of its registered class, and the wrapper cache.
//!
//! Each native node remembers its live Python object, so the same node
//! comes back to Python as the same object while that object is alive
//! (`Symbol('x') is Symbol('x')`, `(x + y).args[0] is x`), as SymPy's
//! cache makes equal objects identical.
//!
//! The node's [`Expr::host_slot`] holds a borrowed pointer to the object:
//! the cache never keeps a wrapper alive, so wrappers die as usual and the
//! wrapper's `Drop` clears the slot. Only objects built for the node's
//! registered class are cached, never the bare `Base` fallback.
//!
//! Safety rests on the GIL: the extension is built for the stable ABI,
//! which free-threaded Pythons don't support, so every read and write of a
//! slot happens with the GIL held, and a non-null slot points to an object
//! whose `Drop` has not run yet.
#[allow(unused_imports)]
use bela_logic::prelude::*;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_polytools::prelude::PolyBasicContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use bela_core::{Expr, Node};
use pyo3::ffi;
use pyo3::prelude::*;
use pyo3::types::{PyTuple, PyType};

use super::{PENDING, PyExpr, REGISTRY, opaque, singleton_name, take_callback_error};

/// Bumped when a registered class is replaced: wrappers made before are of
/// the old class, so the cache ignores them.
static EPOCH: AtomicU32 = AtomicU32::new(0);

pub(crate) fn epoch() -> u32 {
    EPOCH.load(Relaxed)
}

pub(crate) fn new_epoch() {
    EPOCH.fetch_add(1, Relaxed);
}

/// The live Python object of `e`, if there is one.
#[inline]
pub(crate) fn cached<'py>(py: Python<'py>, e: &Expr) -> Option<Bound<'py, PyAny>> {
    let p = e.host_slot().load(Relaxed).cast::<ffi::PyObject>();
    if p.is_null() {
        return None;
    }
    // SAFETY: with the GIL held, a non-null slot points to a `PyExpr`
    // whose `Drop` hasn't run (it clears the slot). An object with no
    // references left is being deallocated (its weakref callbacks or the
    // clearing of its attributes can run Python code that gets here), so
    // it must not be handed out again.
    unsafe {
        if ffi::Py_REFCNT(p) <= 0 {
            return None;
        }
        let obj = Bound::from_borrowed_ptr(py, p);
        (obj.cast_unchecked::<PyExpr>().get().epoch.load(Relaxed) == epoch()).then_some(obj)
    }
}

/// Make `obj`, a new `PyExpr` of its node's registered class, the node's
/// cached object.
#[inline]
pub(crate) fn remember(obj: &Bound<'_, PyAny>) {
    if let Ok(w) = obj.cast::<PyExpr>() {
        w.get()
            .inner
            .host_slot()
            .store(obj.as_ptr().cast(), Relaxed);
    }
}

/// Whether a symbol of a `Symbol` subclass whose objects have a `__dict__`
/// was made (`clear_cache()` makes its constructor make a new object, so
/// several may live): the nodes made after hold on to its objects (see
/// `keep_args`). The instances of other user classes are in nodes that
/// `has_opaque`.
static SEVERAL_SYMBOLS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn several_objects() {
    SEVERAL_SYMBOLS.store(true, Relaxed);
}

/// The new object `obj` of `e`: if an argument of `e` is an instance of a
/// user class, of which several objects may live, `obj` keeps the
/// arguments' objects now (its `args`), as a SymPy container keeps the
/// objects it was made of, rather than the ones current when its `args`
/// are first asked for.
#[inline]
pub(crate) fn keep_args(py: Python<'_>, obj: &Bound<'_, PyAny>, e: &Expr) -> PyResult<()> {
    if !(e.has_opaque() || SEVERAL_SYMBOLS.load(Relaxed)) || e.args().is_empty() {
        return Ok(());
    }
    if !e
        .args()
        .iter()
        .any(|arg| arg.has_opaque() || super::node_state::stateful(arg))
    {
        return Ok(());
    }
    if let Ok(w) = obj.cast::<PyExpr>() {
        let _below = objects_below(py, e)?;
        args_of(py, w.get())?;
    }
    Ok(())
}

/// The objects that making the objects of `e`'s arguments needs, made one by
/// one from the innermost: each would otherwise make those of its own
/// arguments (see [`keep_args`]), as deep as `e` is. They are found again by
/// [`cached`] while the result is held.
fn objects_below<'py>(py: Python<'py>, e: &Expr) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let missing = |a: &Expr| a.has_opaque() && !a.args().is_empty() && cached(py, a).is_none();
    let mut made = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<(&Expr, bool)> = Vec::new();
    stack.extend(e.args().iter().filter(|a| missing(a)).map(|a| (a, false)));
    while let Some((a, ready)) = stack.pop() {
        if ready {
            made.push(Out(a.clone()).into_pyobject(py)?);
        } else if seen.insert(a.id()) {
            stack.push((a, true));
            stack.extend(a.args().iter().filter(|b| missing(b)).map(|b| (b, false)));
        }
    }
    Ok(made)
}

/// The object a cached constructor (`Symbol`, a function application,
/// `Add` by an operator) returns for `e`: the node's live object, unless
/// it was made before the last `clear_cache()`, which empties SymPy's
/// cache so the constructor makes a new object.
pub(crate) fn constructed<'py>(py: Python<'py>, e: Expr) -> PyResult<Bound<'py, PyAny>> {
    let clears = super::node_state::clears();
    if clears != 0
        && let Some(obj) = cached(py, &e)
        && obj.cast::<PyExpr>().is_ok_and(|w| w.get().born != clears)
    {
        forget(&e);
    }
    Out(e).into_pyobject(py)
}

/// [`constructed`] for a constructor SymPy caches with `cacheit`
/// (`Pow.__new__`, `Function.__new__`): a new object is also held, as
/// SymPy's cache holds its results (`node_state::hold`, emptied by
/// `clear_cache()`), so calling the constructor again finds it alive.
pub(crate) fn constructed_held<'py>(py: Python<'py>, e: Expr) -> PyResult<Bound<'py, PyAny>> {
    let clears = super::node_state::clears();
    let hit = cached(py, &e).filter(|obj| {
        // SAFETY: `cached` hands out only `PyExpr` objects.
        unsafe { obj.cast_unchecked::<PyExpr>() }.get().born == clears
    });
    if let Some(obj) = &hit
        // The live object of a node that is not a host-held value (those
        // are `Opaque` nodes, whose conversion has cases of its own).
        && !matches!(e.node(), bela_core::Node::Opaque(..))
    {
        take_callback_error()?;
        return Ok(obj.clone());
    }
    let live = hit.is_some();
    let obj = constructed(py, e)?;
    if !live && obj.cast::<PyExpr>().is_ok() {
        super::node_state::hold(&obj);
    }
    Ok(obj)
}

/// A new object of `e`, as an uncached constructor (`Basic.__new__` of a
/// container such as `Tuple`) makes; it is the node's object from now on.
pub(crate) fn fresh<'py>(py: Python<'py>, e: Expr) -> PyResult<Bound<'py, PyAny>> {
    forget(&e);
    Out(e).into_pyobject(py)
}

/// Forget the cached object of `e`, so the next crossing builds a new one
/// (for a constructor that, as SymPy's `Basic.__new__`, makes a new object
/// each time).
pub(crate) fn forget(e: &Expr) {
    e.host_slot().store(std::ptr::null_mut(), Relaxed);
}

impl Drop for PyExpr {
    fn drop(&mut self) {
        // A poly that never became a node has no cached object.
        let Some(e) = self.inner.get() else {
            return;
        };
        if self.counted.load(Relaxed) {
            super::node_state::detach(e);
        }
        let slot = e.host_slot();
        let p = slot.load(Relaxed).cast::<ffi::PyObject>();
        // SAFETY: as in `cached`; this runs in `tp_dealloc`, with the GIL.
        // The cached object is this one when it has no references left
        // (another wrapper of the node being deallocated in the meantime
        // only makes the cache miss once).
        if !p.is_null() && unsafe { ffi::Py_REFCNT(p) } <= 0 {
            slot.store(std::ptr::null_mut(), Relaxed);
        }
    }
}

impl PyExpr {
    pub(crate) fn of(inner: Expr) -> PyExpr {
        PyExpr::of_lazy(LazyExpr::ready(inner))
    }

    pub(crate) fn of_lazy(inner: LazyExpr) -> PyExpr {
        PyExpr {
            inner,
            epoch: AtomicU32::new(epoch()),
            born: super::node_state::clears(),
            args: std::sync::OnceLock::new(),
            argset: std::sync::OnceLock::new(),
            counted: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

/// `w.args`: the tuple of its arguments' objects, made once and kept with
/// the wrapper (as SymPy keeps `_args`), so every access returns the same
/// tuple of the same objects instead of boxing each argument again.
///
/// A wrapper of a replaced class (an older epoch) keeps nothing: its
/// arguments must come back as instances of the current classes.
pub(crate) fn args_of<'py>(py: Python<'py>, w: &PyExpr) -> PyResult<Bound<'py, PyTuple>> {
    let current = w.epoch.load(Relaxed) == epoch();
    if let Some(t) = w.args.get() {
        if current && let Ok(t) = t.bind(py).cast::<PyTuple>() {
            return Ok(t.clone());
        }
        // A cached string is the name of an atom, never an argument.
        // In particular, a lazy symbol's empty args need no hashable key.
        if t.bind(py).is_instance_of::<pyo3::types::PyString>() {
            return Ok(PyTuple::empty(py));
        }
    }
    if matches!(w.inner.node(), Node::Symbol(_) | Node::Str(_)) {
        return Ok(PyTuple::empty(py));
    }
    let t = PyTuple::new(
        py,
        bela_core::order::sympy_args_iter(&w.inner)
            .cloned()
            .map(Out),
    )?;
    if !current {
        return Ok(t);
    }
    // Boxing an argument can run Python code that asked for the same
    // tuple first: keep that one.
    let _ = w.args.set(t.unbind().into_any());
    Ok(w.args
        .get()
        .expect("just set")
        .bind(py)
        .cast::<PyTuple>()?
        .clone())
}

/// `w._argset` of an `And`/`Or` wrapper: the frozenset of its arguments'
/// objects (those of `w.args`), added in the order of SymPy's `_argset`
/// (`Context::boolean_argset`), made once and kept with the wrapper, as
/// SymPy keeps `_argset` (so `conjuncts(e) is conjuncts(e)`).
pub(crate) fn argset_of<'py>(
    py: Python<'py>,
    w: &PyExpr,
) -> PyResult<Bound<'py, pyo3::types::PyFrozenSet>> {
    if let Some(s) = w.argset.get()
        && w.epoch.load(Relaxed) == epoch()
    {
        return Ok(s.bind(py).cast::<pyo3::types::PyFrozenSet>()?.clone());
    }
    let args = args_of(py, w)?;
    let order = w.inner.context().boolean_argset(&w.inner);
    let plain: Vec<&Expr> = bela_core::order::sympy_args_iter(&w.inner).collect();
    let mut items = Vec::with_capacity(order.len());
    for a in &order {
        let i = plain.iter().position(|b| *b == a).unwrap_or(0);
        items.push(args.get_item(i)?);
    }
    let s = pyo3::types::PyFrozenSet::new(py, items)?;
    if w.epoch.load(Relaxed) != epoch() {
        return Ok(s);
    }
    let _ = w.argset.set(s.unbind().into_any());
    Ok(w.argset
        .get()
        .expect("just set")
        .bind(py)
        .cast::<pyo3::types::PyFrozenSet>()?
        .clone())
}

/// `w.name` of a symbol, a function application or a `Str`, else None;
/// a symbol's or `Str`'s string made once and kept with the wrapper (in
/// the slot its empty `args` don't use), as SymPy keeps the `name`
/// attribute.
pub(crate) fn name_of<'py>(py: Python<'py>, w: &PyExpr) -> Option<Bound<'py, PyAny>> {
    // __xnew__ may know the name before the instance's custom hashable
    // content is initialized. Reading it must not force that lazy node.
    if let Some(name) = w.args.get()
        && name.bind(py).is_instance_of::<pyo3::types::PyString>()
    {
        return Some(name.bind(py).clone());
    }
    let name = match w.inner.node() {
        Node::Symbol(s) => s.name(),
        Node::Str(s) => s,
        Node::Func(f, _) => return Some(pyo3::types::PyString::new(py, f.name()).into_any()),
        _ => return None,
    };
    let s = w
        .args
        .get_or_init(|| pyo3::types::PyString::new(py, name).into_any().unbind());
    Some(s.bind(py).clone())
}

/// Builds the node of a lazy `PyExpr` from its object.
pub(crate) type BuildNode = Box<dyn Fn(*mut ffi::PyObject) -> Expr + Send + Sync>;

/// The node of a `PyExpr`: given, or built on first use: for a `Poly`
/// made by poly arithmetic from the native poly, so that polys that never
/// meet an expression never build one; for a symbol of a `Symbol`
/// subclass with a `_hashable_content` of its own, once the attributes
/// that content reads are set.
pub(crate) struct LazyExpr {
    cell: std::sync::OnceLock<Expr>,
    /// The native poly and whether it is a `PurePoly`, for a lazy node.
    poly: Option<(Py<super::PyPoly>, bool)>,
    /// Else the builder of a lazy node, called with the object.
    build: Option<BuildNode>,
    /// The Python object holding this, made the node's cached object
    /// when the node is built.
    owner: std::sync::atomic::AtomicPtr<ffi::PyObject>,
}

impl LazyExpr {
    pub(crate) fn ready(e: Expr) -> LazyExpr {
        LazyExpr {
            cell: std::sync::OnceLock::from(e),
            poly: None,
            build: None,
            owner: std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()),
        }
    }

    fn poly(rep: Py<super::PyPoly>, pure: bool) -> LazyExpr {
        LazyExpr {
            cell: std::sync::OnceLock::new(),
            poly: Some((rep, pure)),
            build: None,
            owner: std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()),
        }
    }

    /// A node `build` makes from the object on first use.
    pub(crate) fn built(build: BuildNode) -> LazyExpr {
        LazyExpr {
            cell: std::sync::OnceLock::new(),
            poly: None,
            build: Some(build),
            owner: std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()),
        }
    }

    /// The native poly of a `Poly` object and whether it is a `PurePoly`.
    pub(crate) fn poly_rep(&self) -> Option<(&Py<super::PyPoly>, bool)> {
        self.poly.as_ref().map(|(r, p)| (r, *p))
    }

    /// The node, if it has been built.
    pub(crate) fn get(&self) -> Option<&Expr> {
        self.cell.get()
    }

    /// Record the Python object holding this (a borrowed pointer: the
    /// object owns this).
    pub(crate) fn set_owner(&self, obj: &Bound<'_, PyAny>) {
        self.owner.store(obj.as_ptr(), Relaxed);
    }
}

impl std::ops::Deref for LazyExpr {
    type Target = Expr;

    #[inline]
    fn deref(&self) -> &Expr {
        if let Some(e) = self.cell.get() {
            return e;
        }
        self.cell.get_or_init(|| {
            let owner = self.owner.load(Relaxed);
            let e = match (&self.poly, &self.build) {
                (Some((rep, pure)), _) => super::ctx().poly_node(&rep.get().inner, *pure),
                (None, Some(build)) => build(owner),
                (None, None) => unreachable!("a lazy node has a source"),
            };
            // The object is the node's object while it lives, as
            // when the node is made first (with the GIL held, as in
            // `cached`; without it the cache just misses).
            if !owner.is_null() && e.host_slot().load(Relaxed).is_null() {
                e.host_slot().store(owner.cast(), Relaxed);
            }
            e
        })
    }
}

/// An expression returned to Python, as an instance of its registered class.
pub(crate) struct Out(pub(crate) Expr);

impl<'py> IntoPyObject<'py> for Out {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        take_callback_error()?;
        let e = self.0;
        if bela_core::indexed::is_null(&e) {
            return Ok(py.None().into_bound(py));
        }
        if let Some(s) = bela_core::raw::as_raw_str(&e) {
            return Ok(pyo3::types::PyString::new(py, s).into_any());
        }
        if let Some(f) = bela_core::raw::as_function_class(&e) {
            return function_class(py, f);
        }
        if let Some(o) = crate::core::sympify::raw_object::object(py, &e) {
            return Ok(o);
        }
        if let Some(obj) = cached(py, &e) {
            return Ok(obj);
        }
        // Classes registered by the rest of `import sympy_bela` while another
        // thread loads it are not handed out before it is done.
        super::await_deferred(py)?;
        let slot = plain_slot(&e);
        if let Some(cls) = slot.and_then(|slot| cached_class(py, slot)) {
            let obj = new_instance_raw(py, &cls, e.clone())?;
            remember(&obj);
            keep_args(py, &obj, &e)?;
            return Ok(obj);
        }
        // Engine-owned arrays and dicts, diffgeom objects and host classes
        // are opaque nodes or symbols of a subclass; numbers, sums, products,
        // powers and functions skip their checks.
        if matches!(e.node(), Node::Opaque(..) | Node::Symbol(_)) {
            if let Some(obj) = crate::tensor::array::native_expression(py, &e)? {
                return Ok(obj);
            }
            if let Some(obj) = crate::diffgeom::native_expression(py, &e)? {
                remember(&obj);
                return Ok(obj);
            }
            if let Some(obj) = opaque::instance(py, &e) {
                let obj = obj?;
                remember(&obj);
                keep_args(py, &obj, &e)?;
                return Ok(obj);
            }
        }
        let mut guard = REGISTRY.lock().unwrap();
        let Some(reg) = guard.as_mut() else {
            return Ok(Bound::new(py, PyExpr::of(e))?.into_any());
        };
        let mut singleton = None;
        let cls = if let Node::Apply(h, _) = e.node() {
            reg.function(py, h.id())
        } else {
            let name = registry_name(&e);
            // Only singleton names are ever in `singletons`.
            singleton = singleton_name(name);
            if let Some(s) = singleton.and_then(|s| reg.singletons.get(s)) {
                let s = s.bind(py).clone();
                drop(guard);
                refresh_singleton(&s, &e);
                return Ok(s);
            }
            reg.classes.get(name).map(|c| c.clone_ref(py))
        };
        // Instance metadata may itself contain expressions requiring boxing.
        // Never hold the registry lock across such reentrant construction.
        drop(guard);
        // A class registered by the deferred part of `import sympy_bela`.
        if cls.is_none() && super::load_deferred(py)? {
            return Out(e).into_pyobject(py);
        }
        let cls = match (cls, e.node()) {
            (None, Node::Apply(h, _)) => {
                crate::core::function::undefined_class_of(py, h)?.map(|c| c.unbind())
            }
            (cls, _) => cls,
        };
        let obj = match cls {
            Some(cls) if bela_native::object::class::has_basic_slots(registry_name(&e)) => {
                // A legacy mathematical node has arguments, not the mutable
                // slots of its registered Source class. Reconstruct through
                // that class's shared constructor instead of leaving slots unset.
                let args =
                    PyTuple::new(py, bela_core::order::sympy_args_iter(&e).cloned().map(Out))?;
                return cls.bind(py).call(args, None);
            }
            Some(cls) => {
                if let Some(slot) = slot {
                    cache_class(slot, cls.bind(py));
                }
                new_instance(py, cls.bind(py), e.clone())?
            }
            None => return Ok(Bound::new(py, PyExpr::of(e))?.into_any()),
        };
        if let Some(name) = singleton {
            if let Some(reg) = REGISTRY.lock().unwrap().as_mut() {
                reg.singletons.insert(name, obj.clone().unbind());
            }
        }
        remember(&obj);
        keep_args(py, &obj, &e)?;
        Ok(obj)
    }
}

/// The registry hands out `s`, the singleton object of `e`'s node, in
/// every epoch: make it the node's object of the current one, so the next
/// `Out` of the node finds it without the registry (a class replaced after
/// the singletons were made, as importing `physics` replaces `adjoint`,
/// otherwise sends every `S.Zero` result through the registry lock).
fn refresh_singleton(s: &Bound<'_, PyAny>, e: &Expr) {
    if let Ok(w) = s.cast::<PyExpr>()
        && std::ptr::eq(w.get().inner.host_slot(), e.host_slot())
    {
        w.get().epoch.store(epoch(), Relaxed);
        remember(s);
    }
}

/// The registered classes of the commonest plain node kinds (see
/// [`plain_slot`]), each with the epoch it was registered in plus one (0:
/// none yet), so `Out` finds them without the registry's lock and name
/// lookups. Read and written only with the GIL held (see the module docs).
static CLASS_CACHE: [std::sync::atomic::AtomicPtr<ffi::PyObject>; PLAIN_KINDS.len()] =
    [const { std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) }; PLAIN_KINDS.len()];
static CLASS_EPOCH: [AtomicU32; PLAIN_KINDS.len()] =
    [const { AtomicU32::new(0) }; PLAIN_KINDS.len()];

/// The registry names [`CLASS_CACHE`] keeps: numbers other than the
/// singletons, sums, products and powers. Their nodes take neither the
/// opaque, symbol nor compound conversions of `Out`, and their registry
/// name is their class name.
const PLAIN_KINDS: [&str; 6] = ["Integer", "Rational", "Float", "Add", "Mul", "Pow"];

fn plain_slot(e: &Expr) -> Option<usize> {
    if !matches!(
        e.node(),
        Node::Number(_) | Node::Add(_) | Node::Mul(_) | Node::Pow(_)
    ) {
        return None;
    }
    let name = registry_name(e);
    PLAIN_KINDS.iter().position(|k| *k == name)
}

fn cached_class<'py>(py: Python<'py>, slot: usize) -> Option<Bound<'py, PyType>> {
    if CLASS_EPOCH[slot].load(Relaxed) != epoch().wrapping_add(1) {
        return None;
    }
    let p = CLASS_CACHE[slot].load(Relaxed);
    // SAFETY: with the GIL held, a cached class holds the reference
    // `cache_class` took.
    (!p.is_null())
        .then(|| unsafe { Bound::from_borrowed_ptr(py, p).cast_into_unchecked::<PyType>() })
}

/// Remember `cls`, the registered class of the kind in `slot`, for this
/// epoch (a class with the basic-slots layout is never cached: `Out`
/// constructs those through the class).
fn cache_class(slot: usize, cls: &Bound<'_, PyType>) {
    if bela_native::object::class::has_basic_slots(PLAIN_KINDS[slot]) {
        return;
    }
    let new = cls.clone().into_ptr();
    let old = CLASS_CACHE[slot].swap(new, Relaxed);
    CLASS_EPOCH[slot].store(epoch().wrapping_add(1), Relaxed);
    if !old.is_null() {
        // SAFETY: the reference an earlier call took, released with the GIL.
        unsafe { ffi::Py_DecRef(old) };
    }
}

/// The Python class of a function class held as an argument.
pub(crate) fn function_class<'py>(
    py: Python<'py>,
    f: &bela_core::raw::FunctionRef,
) -> PyResult<Bound<'py, PyAny>> {
    use bela_core::raw::FunctionRef;
    super::await_deferred(py)?;
    let cls = REGISTRY.lock().unwrap().as_ref().and_then(|reg| match f {
        FunctionRef::Head(h) => reg.function(py, h.id()),
        FunctionRef::Builtin(b) => reg.classes.get(b.name()).map(|c| c.clone_ref(py)),
    });
    if cls.is_none() && super::load_deferred(py)? {
        return function_class(py, f);
    }
    let cls = match (cls, f) {
        (None, FunctionRef::Head(h)) => {
            crate::core::function::undefined_class_of(py, h)?.map(|c| c.unbind())
        }
        (cls, _) => cls,
    };
    match cls {
        Some(cls) => Ok(cls.into_bound(py).into_any()),
        None => Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "no Python class for the function {}",
            f.name()
        ))),
    }
}

/// Create an instance of `cls` (a registered subclass of `Base`) wrapping
/// `e`. This calls `Base`'s own constructor, bypassing the subclass's
/// `__new__`, which is its user-facing constructor.
pub(crate) fn new_instance<'py>(
    py: Python<'py>,
    cls: &Bound<'py, PyType>,
    e: Expr,
) -> PyResult<Bound<'py, PyAny>> {
    let pid = match e.node() {
        Node::Compound(bela_physics::control::head::PID_CONTROLLER, a) => Some(a[3..7].to_vec()),
        _ => None,
    };
    let tfm = matches!(
        e.node(),
        Node::Compound(bela_physics::control::head::TRANSFER_FUNCTION_MATRIX, _)
    );
    let expr_matrix = if tfm {
        Some(super::ctx().control_matrix_of(&e).map_err(super::err)?)
    } else {
        None
    };
    let state = if matches!(
        e.node(),
        Node::Compound(bela_physics::control::head::STATE_SPACE, _)
    ) {
        Some(e.args().to_vec())
    } else {
        None
    };
    // A poly that crossed into an expression and lost its Python object:
    // its native representation, rebuilt over the node's domain.
    let poly = if bela_core::is_poly_node(&e) {
        Some(super::ctx().poly_of_node(&e).map_err(super::err)?)
    } else {
        None
    };
    let control_view = state.is_some() || tfm;
    let obj = new_instance_raw(py, cls, e)?;
    if let Some(p) = poly {
        obj.setattr(pyo3::intern!(py, "_rep"), super::pp(p))?;
    }
    if let Some(matrices) = state {
        for (name, value) in ["_A", "_B", "_C", "_D"].iter().zip(matrices) {
            obj.setattr(*name, Out(value).into_pyobject(py)?)?;
        }
        let siso = obj.getattr("_D")?.getattr("rows")?.eq(1)?
            && obj.getattr("_D")?.getattr("cols")?.eq(1)?;
        obj.setattr("_is_SISO", siso)?;
        obj.setattr(
            "_clstype",
            PyModule::import(py, "sympy_bela.physics.control.lti")?.getattr(if siso {
                "SISOLinearTimeInvariant"
            } else {
                "MIMOLinearTimeInvariant"
            })?,
        )?;
        obj.setattr("is_StateSpace_object", true)?;
    }

    if let Some(gains) = pid {
        for (name, value) in ["_kp", "_ki", "_kd", "_tf"].iter().zip(gains) {
            obj.setattr(*name, super::Out(value).into_pyobject(py)?)?;
        }
    }
    if let Some(matrix) = expr_matrix {
        obj.setattr("_expr_mat", Out(matrix).into_pyobject(py)?)?;
        obj.setattr("is_StateSpace_object", false)?;
    }
    if control_view {
        crate::native::remember_owned_view(&obj)?;
    }
    Ok(obj)
}

/// Allocate only; constructors with already-computed instance metadata install
/// it themselves, while Out uses new_instance to rebuild default metadata.
pub(crate) fn new_instance_raw<'py>(
    py: Python<'py>,
    cls: &Bound<'py, PyType>,
    e: Expr,
) -> PyResult<Bound<'py, PyAny>> {
    new_instance_lazy(py, cls, LazyExpr::ready(e))
}

pub(crate) fn new_instance_lazy<'py>(
    py: Python<'py>,
    cls: &Bound<'py, PyType>,
    e: LazyExpr,
) -> PyResult<Bound<'py, PyAny>> {
    if let Some(offset) = contents_offset(py) {
        // What `Base.__new__` does, without its argument parsing and the
        // hand-over through `PENDING`: allocate with the class's
        // `tp_alloc` and move the contents in.
        // SAFETY: `cls` is a subtype of `Base` (checked by `_register`),
        // whose instances hold a `PyExpr` at `offset` and nothing else of
        // pyo3's (see `contents_offset`). No Python code runs between the
        // allocation and the write.
        unsafe {
            let tp = cls.as_type_ptr();
            let slot = ffi::PyType_GetSlot(tp, ffi::Py_tp_alloc);
            let alloc: ffi::allocfunc = if slot.is_null() {
                ffi::PyType_GenericAlloc
            } else {
                std::mem::transmute::<*mut std::ffi::c_void, ffi::allocfunc>(slot)
            };
            let obj = alloc(tp, 0);
            if obj.is_null() {
                return Err(PyErr::fetch(py));
            }
            std::ptr::write(
                obj.cast::<u8>().add(offset).cast::<PyExpr>(),
                PyExpr::of_lazy(e),
            );
            return Ok(Bound::from_owned_ptr(py, obj));
        }
    }
    let base = py.get_type::<PyExpr>();
    PENDING.with(|p| *p.borrow_mut() = Some(e));
    let args = PyTuple::empty(py);
    // SAFETY: `Base` is a heap type, so `PyType_GetSlot` gives its `tp_new`,
    // which accepts any subtype of `Base`; `_register` checked that `cls` is
    // one.
    let obj = unsafe {
        let slot = ffi::PyType_GetSlot(base.as_type_ptr(), ffi::Py_tp_new);
        let tp_new: ffi::newfunc = std::mem::transmute(slot);
        Bound::from_owned_ptr_or_err(
            py,
            tp_new(cls.as_type_ptr(), args.as_ptr(), std::ptr::null_mut()),
        )
    };
    PENDING.with(|p| p.borrow_mut().take());
    obj
}

/// Where a `Base` object holds its `PyExpr`, when that is all pyo3 keeps
/// in it (a frozen class with no `__dict__` or weakref slot of its own):
/// then a new object is just allocated and the `PyExpr` moved in.
/// Measured once on an object pyo3 makes; `None` (always taking pyo3's
/// constructor) if the layout is any other.
fn contents_offset(py: Python<'_>) -> Option<usize> {
    static OFFSET: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| {
        let probe = Bound::new(
            py,
            PyExpr::of(super::ctx().integer(bela_core::Integer::from(0))),
        )
        .ok()?;
        let offset = (probe.get() as *const PyExpr as usize).checked_sub(probe.as_ptr() as usize)?;
        let size: usize = py
            .get_type::<PyExpr>()
            .getattr(pyo3::intern!(py, "__basicsize__"))
            .ok()?
            .extract()
            .ok()?;
        (size == offset + std::mem::size_of::<PyExpr>()).then_some(offset)
    })
}

/// The Python class an expression comes back to Python as (what
/// `type(Out(e))` would be), without building its object: `Base` for a
/// node with no registered class.
pub(crate) fn class_of<'py>(py: Python<'py>, e: &Expr) -> Bound<'py, PyType> {
    if let Some(obj) = cached(py, e) {
        return obj.get_type();
    }
    if let Err(err) = super::await_deferred(py) {
        err.write_unraisable(py, None);
    }
    if let Some(cls) = opaque::class_of(py, e) {
        return cls;
    }
    if let Some(cls) = crate::diffgeom::class_of(py, e) {
        return cls;
    }
    let guard = REGISTRY.lock().unwrap();
    let found = guard.as_ref().and_then(|reg| {
        if let Node::Apply(h, _) = e.node() {
            return reg.function(py, h.id()).map(|c| c.into_bound(py));
        }
        let name = registry_name(e);
        match reg.classes.get(name) {
            Some(c) => Some(c.bind(py).clone()),
            None => reg.singletons.get(name).map(|s| s.bind(py).get_type()),
        }
    });
    drop(guard);
    if found.is_none() && deferred_loaded(py) {
        return class_of(py, e);
    }
    found.unwrap_or_else(|| py.get_type::<PyExpr>())
}

/// [`super::load_deferred`] for the lookups that cannot fail: an error
/// loading is reported as unraisable.
fn deferred_loaded(py: Python<'_>) -> bool {
    super::load_deferred(py).unwrap_or_else(|err| {
        err.write_unraisable(py, None);
        false
    })
}

/// Whether `e` is shown by one of the native value classes (native `Matrix`,
/// `Vector`, `Point`, `Ray`, transforms, prime sequences, ...: the classes
/// whose methods are native API operations) rather than by a SymPy dialect
/// class. Native results keep those classes; every other expression is a
/// native `Expression`.
pub(crate) fn is_native_carrier(e: &Expr) -> bool {
    static CLASSES: std::sync::OnceLock<hashbrown::HashSet<&'static str>> =
        std::sync::OnceLock::new();
    if matches!(e.node(), Node::Apply(..)) {
        return false;
    }
    // A declared coordinate has more than a scalar value: its native
    // VectorComponent view also carries the coordinate's domain.
    if registry_name(e) == "VectorComponent" {
        return true;
    }
    CLASSES
        .get_or_init(|| {
            bela_native::OPS
                .iter()
                .filter(|op| op.sympy.starts_with("sympy_bela.ext.native."))
                .filter_map(|op| op.receiver)
                .filter(|class| *class != "Expr")
                .collect()
        })
        .contains(registry_name(e))
}

/// The registered node class of SymPy class name `name`, if any.
pub(crate) fn registered_class<'py>(py: Python<'py>, name: &str) -> Option<Bound<'py, PyType>> {
    if let Err(err) = super::await_deferred(py) {
        err.write_unraisable(py, None);
    }
    let found = REGISTRY
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|reg| reg.classes.get(name).map(|c| c.bind(py).clone()));
    if found.is_none() && deferred_loaded(py) {
        return registered_class(py, name);
    }
    found
}

/// The name a node's class is registered under: its SymPy class name,
/// except where two classes share one: `geometry.Point` (as
/// `sympy.vector`'s `Point` is `Point`) and codegen classes such as
/// `pynodes.List`.
fn registry_name(e: &Expr) -> &str {
    match e.node() {
        Node::Compound(k, _)
            if bela_geometry::GeomClass::of(*k) == Some(bela_geometry::GeomClass::Point) =>
        {
            "geometry.Point"
        }
        Node::Compound(_, _) if let Some(c) = bela_codegen::codegen_class(e) => c.registry_key(),
        Node::Compound(k, _) if let Some(c) = bela_physics::secondquant::SqClass::of(*k) => {
            c.registry_key()
        }
        _ => bela_core::order::class_name(e),
    }
}

/// The `Poly` (or `PurePoly`) object of the native poly `rep`: its node's
/// live object, or a new one of the registered class holding `rep`.
#[pyfunction]
pub(crate) fn _poly_basic<'py>(
    py: Python<'py>,
    rep: Bound<'py, super::PyPoly>,
    pure: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let name = if pure { "PurePoly" } else { "Poly" };
    let cls = REGISTRY
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|r| r.classes.get(name).map(|c| c.clone_ref(py)));
    let Some(cls) = cls else {
        return Err(pyo3::exceptions::PyRuntimeError::new_err(format!(
            "{name} is not registered"
        )));
    };
    let lazy = LazyExpr::poly(rep.clone().unbind(), pure);
    let obj = new_instance_lazy(py, cls.bind(py), lazy)?;
    if let Ok(w) = obj.cast::<PyExpr>() {
        w.get().inner.owner.store(obj.as_ptr(), Relaxed);
    }
    // A polynomial's generators can be stateful Basic instances too.
    // Keep their actual objects through the ordinary args graph, as Out
    // does for every other expression containing stateful descendants.
    let stateful = rep.get().inner.gens.iter().any(super::node_state::stateful);
    obj.setattr(pyo3::intern!(py, "_rep"), rep)?;
    if stateful && let Ok(wrapper) = obj.cast::<PyExpr>() {
        keep_args(py, &obj, &wrapper.get().inner)?;
    }
    Ok(obj)
}

impl PartialEq<Expr> for LazyExpr {
    fn eq(&self, other: &Expr) -> bool {
        **self == *other
    }
}
