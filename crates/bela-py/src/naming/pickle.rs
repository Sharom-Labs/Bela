//! Pickling and copying with renamed classes.
//!
//! `pickle` stores a class by its `__module__` and `__qualname__`, which
//! for a renamed class name SymPy's module, not bela's. So a renamed
//! class's instances reduce through [`reduce_ex`], which swaps each renamed
//! class in the reduction for a [`ClassRef`] naming where bela has it; a
//! `ClassRef` unpickles as the class itself. Classes with a bela
//! metaclass (`sin`, predicates, kinds) pickle the same way through
//! `copyreg`. (A renamed class with metaclass `type`, pickled on its own,
//! is still stored by name: pickle consults nothing for those.)

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyModule, PyString, PyTuple, PyType, PyWeakrefReference};

use super::{class_ref, module_of};

/// A renamed class, by where bela has it: unpickles as the class, and
/// calls it (what `copy` does with a reduction it doesn't pickle).
#[pyclass(frozen, module = "sympy_bela._sympy_bela.naming")]
pub(crate) struct ClassRef {
    // Only immutable strings: this tuple cannot lead back to the class.
    home: Py<PyTuple>,
    empty_call: PyOnceLock<Py<PyTuple>>,
    empty_new: PyOnceLock<Py<PyTuple>>,
}

pub(super) fn reference<'py>(
    py: Python<'py>,
    module: &str,
    path: &str,
) -> PyResult<Bound<'py, ClassRef>> {
    Bound::new(
        py,
        ClassRef {
            home: (module, path).into_pyobject(py)?.unbind(),
            empty_call: PyOnceLock::new(),
            empty_new: PyOnceLock::new(),
        },
    )
}

#[pymethods]
impl ClassRef {
    fn __reduce__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(
            py,
            [load_class_fn(py)?, self.home.bind(py).clone().into_any()],
        )
    }

    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.resolve(py)?.call(args, kwargs)
    }
}

impl ClassRef {
    /// A direct class-constructor reduction needs no intermediate ClassRef
    /// object on the pickle stack. Empty calls (notably singletons) share
    /// their entire immutable reduction, without retaining an instance.
    #[inline]
    fn empty_reduction<'py>(&self, py: Python<'py>, new: bool) -> PyResult<Bound<'py, PyTuple>> {
        let cell = if new {
            &self.empty_new
        } else {
            &self.empty_call
        };
        cell.get_or_try_init(py, || {
            let home = self.home.bind(py);
            let module: String = home.get_item(0)?.extract()?;
            let path: String = home.get_item(1)?.extract()?;
            let mode = if new { "new" } else { "call" };
            let name = format!("_{mode}_{}__{}", escape_home(&module), escape_home(&path));
            let helper = py.import("sympy_bela._sympy_bela.naming")?.getattr(name)?;
            Ok::<_, PyErr>((helper, PyTuple::empty(py)).into_pyobject(py)?.unbind())
        })
        .map(|rv| rv.bind(py).clone())
    }

    fn call_reduction<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        new: bool,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let py = args.py();
        let empty = self.empty_reduction(py, new)?;
        if args.is_empty() {
            Ok(empty)
        } else {
            PyTuple::new(py, [empty.get_item(0)?, args.clone().into_any()])
        }
    }

    fn resolve<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let home = self.home.bind(py);
        load_class(
            py,
            home.get_item(0)?.cast::<PyString>()?,
            home.get_item(1)?.cast::<PyString>()?,
        )
    }
}

/// A stable, injective single attribute name, including nested class paths.
/// Underscores are escaped too, so `A.B` cannot collide with `A_dB`.
fn escape_home(path: &str) -> String {
    let mut name = String::new();
    for ch in path.chars() {
        match ch {
            '_' => name.push_str("_u"),
            '.' => name.push_str("_d"),
            ch => name.push(ch),
        }
    }
    name
}

fn unescape_home(name: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = name.chars();
    while let Some(ch) = chars.next() {
        out.push(if ch == '_' {
            match chars.next()? {
                'u' => '_',
                'd' => '.',
                _ => return None,
            }
        } else {
            ch
        });
    }
    Some(out)
}

/// Resolve stable metadata names without importing the class module, allocating
/// eager helpers, leaking C strings or retaining classes in native closures.
#[pyfunction]
fn __getattr__<'py>(py: Python<'py>, name: &Bound<'py, PyString>) -> PyResult<Bound<'py, PyAny>> {
    // Global pickle identity checks dominate live lookups: only decode homes
    // on a miss. Reading the weak dictionary's data avoids a Python method
    // call; insertion/removal remain owned by WeakValueDictionary itself.
    static DATA: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    let data = DATA.get_or_try_init(py, || -> PyResult<Py<PyDict>> {
        constructors(py)?
            .getattr("data")?
            .cast_into_exact::<PyDict>()
            .map(Bound::unbind)
            .map_err(Into::into)
    })?;
    if let Some(reference) = data.bind(py).get_item(name)? {
        if let Some(helper) = reference.cast::<PyWeakrefReference>()?.upgrade() {
            return Ok(helper);
        }
    }
    // Reuse the incoming Python key on live hits. Converting it to &str and
    // back would allocate and hash a new Python string for every pickle check.
    let name = name.to_str()?;
    let new = name.starts_with("_new_");
    let home = name
        .strip_prefix("_new_")
        .or_else(|| name.strip_prefix("_call_"))
        .and_then(|s| s.split_once("__"))
        .and_then(|(module, path)| Some((unescape_home(module)?, unescape_home(path)?)));
    let Some((module, path)) = home.filter(|(m, p)| {
        !m.is_empty()
            && !p.is_empty()
            && name
                == format!(
                    "_{}_{}__{}",
                    if new { "new" } else { "call" },
                    escape_home(m),
                    escape_home(p)
                )
    }) else {
        return Err(pyo3::exceptions::PyAttributeError::new_err(format!(
            "module 'sympy_bela._sympy_bela.naming' has no attribute '{name}'"
        )));
    };
    let registry = constructors(py)?;
    let helper = super::constructor::make(py, &module, &path, name, new)?;
    // Only the finite, generated public-home whitelist gets a direct export.
    // These helpers own immutable names ONLY, never their current class or
    // module. Pickle's repeated global identity checks then use the module's
    // ordinary dictionary instead of a missing-attribute/weak-lookup dispatch.
    // Arbitrary dynamic homes remain weak: the callback removes their keys as
    // well as values. An externally held helper remains globally discoverable
    // even after its class/module has retired, without retaining either one.
    registry.set_item(name, &helper)?;
    if super::homes::known_constructor(&module, &path) {
        py.import("sympy_bela._sympy_bela.naming")?
            .setattr(name, &helper)?;
    }
    Ok(helper)
}

pub(super) fn constructors(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static REGISTRY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    REGISTRY
        .get_or_try_init(py, || {
            py.import("weakref")?
                .getattr("WeakValueDictionary")?
                .call0()
                .map(Bound::unbind)
        })
        .map(|registry| registry.bind(py))
}

/// `_load_class(module, path)`: attribute `path` (dotted) of `module`.
#[pyfunction]
#[pyo3(name = "_load_class")]
fn load_class<'py>(
    py: Python<'py>,
    module: &Bound<'py, PyString>,
    path: &Bound<'py, PyString>,
) -> PyResult<Bound<'py, PyAny>> {
    let mut obj = load_module(py, module)?;
    let name = path.to_str()?;
    if !name.contains('.') {
        return obj.getattr(path);
    }
    for part in name.split('.') {
        obj = obj.getattr(part)?;
    }
    Ok(obj)
}

#[inline]
pub(super) fn load_module<'py>(
    py: Python<'py>,
    module: &Bound<'py, PyString>,
) -> PyResult<Bound<'py, PyAny>> {
    // Use the interpreter's current module entry, not a cached class or
    // module. This preserves replacements and avoids re-running __import__
    // for every constructor in a copy/pickle round trip. PyImport_GetModule
    // also observes the import-initialization lock.
    // SAFETY: module is a live Python string; the stable-ABI API returns a
    // new reference, or null for a missing module/error.
    let ptr = unsafe { pyo3::ffi::PyImport_GetModule(module.as_ptr()) };
    let obj = if ptr.is_null() {
        if PyErr::occurred(py) {
            return Err(PyErr::fetch(py));
        }
        py.import(module)?.into_any()
    } else {
        // SAFETY: the non-null pointer owns the new reference above.
        let obj = unsafe { Bound::from_owned_ptr(py, ptr) };
        if obj.is_none() {
            py.import(module)?.into_any()
        } else {
            obj
        }
    };
    Ok(obj)
}

/// Resolve and call a renamed class, preserving its ordinary constructor
/// (including any later replacement), rather than serializing a ClassRef.
#[pyfunction]
#[pyo3(signature = (module, path, args=None))]
fn _call_class<'py>(
    py: Python<'py>,
    module: &Bound<'py, PyString>,
    path: &Bound<'py, PyString>,
    args: Option<&Bound<'py, PyTuple>>,
) -> PyResult<Bound<'py, PyAny>> {
    let cls = load_class(py, module, path)?;
    match args.filter(|args| !args.is_empty()) {
        Some(args) => cls.call1(args),
        None => cls.call0(),
    }
}

/// NEWOBJ semantics without an intermediate pickled ClassRef. In particular,
/// __init__ must not run, and the current __new__ must still be called.
#[pyfunction]
#[pyo3(signature = (module, path, args=None))]
fn _new_class<'py>(
    py: Python<'py>,
    module: &Bound<'py, PyString>,
    path: &Bound<'py, PyString>,
    args: Option<&Bound<'py, PyTuple>>,
) -> PyResult<Bound<'py, PyAny>> {
    let cls = load_class(py, module, path)?;
    call_new(&cls, args)
}

pub(super) fn call_new<'py>(
    cls: &Bound<'py, PyAny>,
    args: Option<&Bound<'py, PyTuple>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let Some(args) = args.filter(|args| !args.is_empty()) else {
        return cls.call_method1(pyo3::intern!(py, "__new__"), (cls,));
    };
    let mut all = vec![cls.clone()];
    all.extend(args.iter());
    cls.call_method1(pyo3::intern!(py, "__new__"), PyTuple::new(py, all)?)
}

fn naming_attr<'py>(
    py: Python<'py>,
    cell: &'static PyOnceLock<Py<PyAny>>,
    name: &str,
) -> PyResult<Bound<'py, PyAny>> {
    cell.get_or_try_init(py, || {
        Ok::<_, PyErr>(
            py.import("sympy_bela._sympy_bela.naming")?
                .getattr(name)?
                .unbind(),
        )
    })
    .map(|f| f.bind(py).clone())
}

fn load_class_fn(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static F: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    naming_attr(py, &F, "_load_class")
}

/// `obj` as a [`ClassRef`] if it is a renamed class, else itself.
fn by_ref<'py>(obj: Bound<'py, PyAny>) -> PyResult<(Bound<'py, PyAny>, bool)> {
    match class_ref(&obj)? {
        Some(reference) => Ok((reference, true)),
        None => Ok((obj, false)),
    }
}

/// A [`ClassRef`] resolved to its class; anything else unchanged.
fn deref<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    match obj.cast::<ClassRef>() {
        Ok(r) => r.get().resolve(obj.py()),
        Err(_) => Ok(obj.clone()),
    }
}

/// `_newobj(cls, *args)`: `copyreg.__newobj__` for a [`ClassRef`].
#[pyfunction]
#[pyo3(signature = (cls, *args))]
fn _newobj<'py>(
    cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let cls = deref(cls)?;
    let mut all = vec![cls.clone()];
    all.extend(args.iter());
    cls.call_method1(
        pyo3::intern!(cls.py(), "__new__"),
        PyTuple::new(cls.py(), all)?,
    )
}

/// `_newobj_ex(cls, args, kwargs)`: `copyreg.__newobj_ex__` for a
/// [`ClassRef`].
#[pyfunction]
fn _newobj_ex<'py>(
    cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let cls = deref(cls)?;
    let mut all = vec![cls.clone()];
    all.extend(args.iter());
    cls.getattr(pyo3::intern!(cls.py(), "__new__"))?
        .call(PyTuple::new(cls.py(), all)?, kwargs)
}

/// `(copyreg.__newobj_ex__, (cls, args, kwargs))`, what `object`'s
/// `__reduce_ex__` makes of `__getnewargs_ex__`, with `cls` by
/// [`ClassRef`] if it is renamed.
pub(crate) fn newobj_ex<'py>(
    cls: Bound<'py, PyAny>,
    args: Bound<'py, PyAny>,
    kwargs: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyTuple>> {
    let py = cls.py();
    static F: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let (cls, _) = by_ref(cls)?;
    PyTuple::new(
        py,
        [
            naming_attr(py, &F, "_newobj_ex")?,
            PyTuple::new(py, [cls, args, kwargs])?.into_any(),
        ],
    )
}

/// `obj.__reduce_ex__(protocol)` as `object`'s, with renamed classes in
/// its callable and arguments by [`ClassRef`].
#[inline]
fn reduce_ex<'py>(
    obj: &Bound<'py, PyAny>,
    protocol: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    // SymPy's `Basic.__reduce_ex__`: the old protocols can't store the
    // instances' slots.
    if protocol.extract::<i64>().is_ok_and(|p| p < 2)
        && obj.is_instance(&crate::core::basic_class(py)?)?
    {
        return Err(pyo3::exceptions::PyNotImplementedError::new_err(
            "Only pickle protocol 2 or higher is supported by SymPy",
        ));
    }
    static OBJECT_REDUCE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let reduce = OBJECT_REDUCE.get_or_try_init(py, || {
        Ok::<_, PyErr>(py.get_type::<PyAny>().getattr("__reduce_ex__")?.unbind())
    })?;
    let rv = reduce.bind(py).call1((obj, protocol))?;
    let Ok(parts) = rv.cast_exact::<PyTuple>().or_else(|_| rv.cast::<PyTuple>()) else {
        return Ok(rv);
    };
    let parts_len = parts.len();
    if parts_len < 2 {
        return Ok(rv);
    }
    let args_obj = parts.get_borrowed_item(1)?;
    let Ok(args) = args_obj
        .cast_exact::<PyTuple>()
        .or_else(|_| args_obj.cast::<PyTuple>())
    else {
        return Ok(rv);
    };
    let func = parts.get_borrowed_item(0)?;
    // object.__reduce_ex__ does the complete newargs/state protocol in C.
    // Keep NEWOBJ's constructor semantics while avoiding a nested ClassRef
    // reduction for renamed atoms, especially zero-argument singletons.
    static NEWOBJ: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let args_len = args.len();
    if parts_len > 2 && args_len != 0 {
        let newobj = NEWOBJ.get_or_try_init(py, || {
            Ok::<_, PyErr>(py.import("copyreg")?.getattr("__newobj__")?.unbind())
        })?;
        if func.is(newobj.bind(py))
            && let Some(reference) = class_ref(&*args.get_borrowed_item(0)?)?
            && (args_len == 1
                || !args
                    .iter_borrowed()
                    .skip(1)
                    .any(|arg| arg.is_instance_of::<PyType>()))
        {
            let reference = reference.cast_exact::<ClassRef>()?.get();
            let reduction = if args_len == 1 {
                reference.empty_reduction(py, true)?
            } else {
                reference.call_reduction(&args.get_slice(1, args_len), true)?
            };
            if (2..parts_len).all(|i| parts.get_borrowed_item(i).is_ok_and(|part| part.is_none())) {
                return Ok(reduction.into_any());
            }
            let mut out: Vec<_> = reduction.iter().collect();
            out.extend(parts.iter().skip(2));
            return Ok(PyTuple::new(py, out)?.into_any());
        }
    }
    if parts_len == 2
        && let Some(reference) = class_ref(&func)?
        // Class-valued arguments need the ordinary per-argument rewriting.
        && !args.iter().any(|arg| arg.is_instance_of::<PyType>())
    {
        return Ok(reference
            .cast_exact::<ClassRef>()?
            .get()
            .call_reduction(&args, false)?
            .into_any());
    }
    let (mut func, mut changed) = by_ref(func.to_owned())?;
    let mut new_args = Vec::with_capacity(args.len());
    for a in args.iter() {
        let (a, c) = by_ref(a)?;
        changed |= c;
        new_args.push(a);
    }
    if !changed {
        return Ok(rv);
    }
    // Most native reducers contain no renamed classes at all. Don't import
    // copyreg or inspect its helpers until a replacement is actually needed.
    static NEWOBJ_EX: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let newobj = NEWOBJ.get_or_try_init(py, || {
        Ok::<_, PyErr>(py.import("copyreg")?.getattr("__newobj__")?.unbind())
    })?;
    let newobj_ex = NEWOBJ_EX.get_or_try_init(py, || {
        Ok::<_, PyErr>(py.import("copyreg")?.getattr("__newobj_ex__")?.unbind())
    })?;
    if func.is(newobj.bind(py)) {
        static F: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        func = naming_attr(py, &F, "_newobj")?;
    } else if func.is(newobj_ex.bind(py)) {
        static F: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        func = naming_attr(py, &F, "_newobj_ex")?;
    }
    let mut out = vec![func, PyTuple::new(py, new_args)?.into_any()];
    out.extend(parts.iter().skip(2));
    Ok(PyTuple::new(py, out)?.into_any())
}

/// The native method descriptor binds and vectorcalls without allocating a
/// Rust callable wrapper. CPython traverses the bound method's owner for GC.
struct ReduceExDef(pyo3::ffi::PyMethodDef);

// SAFETY: this definition contains only immutable static strings and a code
// pointer, never Python objects. CPython only reads the shared definition.
unsafe impl Sync for ReduceExDef {}

unsafe fn bound_reduce_ex(
    py: Python<'_>,
    obj: *mut pyo3::ffi::PyObject,
    args: *const *mut pyo3::ffi::PyObject,
    nargs: pyo3::ffi::Py_ssize_t,
    kwnames: *mut pyo3::ffi::PyObject,
) -> PyResult<*mut pyo3::ffi::PyObject> {
    // SAFETY: CPython invokes this FASTCALL method with a live owner and
    // argument array; the PyO3 trampoline handles attachment, errors/panics.
    let obj = unsafe { Borrowed::from_ptr(py, obj) };
    let keywords = if kwnames.is_null() {
        None
    } else {
        // SAFETY: a non-null FASTCALL kwnames is a live tuple of strings.
        Some(unsafe { Bound::from_borrowed_ptr(py, kwnames) }.cast_into::<PyTuple>()?)
    };
    let nkwargs = keywords.as_ref().map_or(0, |keys| keys.len());
    if !((nargs == 1 && nkwargs == 0)
        || (nargs == 0
            && nkwargs == 1
            && keywords
                .as_ref()
                .unwrap()
                .get_item(0)?
                .eq(pyo3::intern!(py, "protocol"))?))
    {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "__reduce_ex__() requires exactly one protocol argument",
        ));
    }
    // SAFETY: the validated positional/keyword shape has exactly one value.
    let protocol = unsafe { Borrowed::from_ptr(py, *args) };
    reduce_ex(&obj, &protocol).map(Bound::into_ptr)
}

fn reduce_descriptor(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static DEFINITION: ReduceExDef = ReduceExDef(pyo3::ffi::PyMethodDef {
        ml_name: c"__reduce_ex__".as_ptr(),
        ml_meth: pyo3::ffi::PyMethodDefPointer {
            PyCFunctionFastWithKeywords: pyo3::get_trampoline_function!(
                fastcall_cfunction_with_keywords,
                bound_reduce_ex
            ),
        },
        ml_flags: pyo3::ffi::METH_FASTCALL | pyo3::ffi::METH_KEYWORDS,
        ml_doc: c"__reduce_ex__($self, protocol)\n--\n\nReduce with native class references."
            .as_ptr(),
    });
    static DESCRIPTOR: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    DESCRIPTOR
        .get_or_try_init(py, || {
            // SAFETY: stable-ABI APIs; object accepts every owner's type. The
            // method definition has static lifetime, matching its FASTCALL ABI.
            unsafe {
                Bound::from_owned_ptr_or_err(
                    py,
                    pyo3::ffi::PyDescr_NewMethod(
                        py.get_type::<PyAny>().as_ptr().cast(),
                        std::ptr::addr_of!(DEFINITION.0).cast_mut(),
                    ),
                )
            }
            .map(Bound::unbind)
        })
        .map(|descriptor| descriptor.bind(py).clone())
}

/// `copyreg` reducer for classes of a bela metaclass: a renamed class by
/// [`ClassRef`], any other by name.
#[pyfunction]
fn _reduce_class<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    match class_ref(cls)? {
        Some(reference) => Ok(reference
            .cast::<ClassRef>()?
            .get()
            .__reduce__(py)?
            .into_any()),
        None => cls.getattr(pyo3::intern!(py, "__qualname__")),
    }
}

/// Make renamed `cls` (and its instances) pickle by [`ClassRef`].
pub(super) fn install(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    let name = pyo3::intern!(py, "__reduce_ex__");
    let object = py.get_type::<PyAny>();
    for klass in cls.getattr(pyo3::intern!(py, "__mro__"))?.try_iter()? {
        let klass = klass?;
        if klass
            .getattr(pyo3::intern!(py, "__dict__"))?
            .contains(name)?
        {
            if klass.is(&object) {
                cls.setattr(name, reduce_descriptor(py)?)?;
            }
            break;
        }
    }
    let meta = cls.get_type();
    if !meta.is(py.get_type::<PyType>()) && module_of(meta.as_any())?.starts_with("sympy_bela") {
        let copyreg = py.import("copyreg")?;
        if !copyreg.getattr("dispatch_table")?.contains(&meta)? {
            static F: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
            copyreg.call_method1("pickle", (&meta, naming_attr(py, &F, "_reduce_class")?))?;
        }
    }
    Ok(())
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ClassRef>()?;
    m.add("NativeConstructor", super::constructor::class(m.py())?)?;
    m.add_function(wrap_pyfunction!(__getattr__, m)?)?;
    m.add_function(wrap_pyfunction!(load_class, m)?)?;
    m.add_function(wrap_pyfunction!(_call_class, m)?)?;
    m.add_function(wrap_pyfunction!(_new_class, m)?)?;
    m.add_function(wrap_pyfunction!(_newobj, m)?)?;
    m.add_function(wrap_pyfunction!(_newobj_ex, m)?)?;
    m.add_function(wrap_pyfunction!(_reduce_class, m)?)?;
    Ok(())
}
