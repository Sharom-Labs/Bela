//! `native_method`: a method of the shared native API on a Python class.
//!
//! A small extension type (made with `PyType_FromSpec`, not a `#[pyclass]`)
//! so that it can be what CPython's own method descriptors are: it has
//! `Py_TPFLAGS_METHOD_DESCRIPTOR` (`obj.m(...)` then calls it with the
//! receiver first, without creating a bound method) and its own vectorcall
//! entry (`tp_vectorcall_offset`). Attribute access (`obj.m`) still binds it
//! like a Python function: a builtin method of the receiver when every
//! default is a literal, else a `types.MethodType`. `__signature__` shows
//! the descriptor's parameters with SymPy's default objects; `__name__`,
//! `__qualname__`, `__doc__`, ... live in its `__dict__`.

use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of};
use std::ptr;

use bela_native::{Arith, Fast, OPS};
use pyo3::ffi;
use pyo3::impl_::trampoline::{
    MethodDef, binaryfunc, descrgetfunc, fastcall_cfunction_with_keywords as fastcall,
};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyType;

/// The instance layout.
#[repr(C)]
struct Raw {
    ob_base: ffi::PyObject,
    vectorcall: Option<ffi::vectorcallfunc>,
    dict: *mut ffi::PyObject,
    source_frame: *mut ffi::PyObject,
    op: usize,
    free_module: Option<bela_native_polys::ops::polys::agca::FreeModuleFn>,
}

static TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static FUNCTION_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static PRINT_FUNCTION_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();

/// What a type made by [`create`] is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flavor {
    Method,
    Function,
    /// A printing function (`Op::printer`): a `native_function` whose type
    /// is named as SymPy's `sympy.printing.printer._PrintFunction`.
    PrintFunction,
}

/// The `native_method` type.
pub(super) fn method_type(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    TYPE.get_or_try_init(py, || unsafe { create(py, Flavor::Method) })
        .map(|t| t.bind(py))
}

/// The type of the printing functions (see [`Flavor::PrintFunction`]).
pub(super) fn print_function_type(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    PRINT_FUNCTION_TYPE
        .get_or_try_init(py, || unsafe { create(py, Flavor::PrintFunction) })
        .map(|t| t.bind(py))
}

/// The `native_function` type: a function of the table whose defaults are
/// objects (`simplify(..., measure=count_ops)`, `symbols(..., cls=Symbol)`),
/// which a builtin's text signature cannot show: vectorcall, an exact
/// `__signature__`, pickled by name.
pub(super) fn function_type(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    FUNCTION_TYPE
        .get_or_try_init(py, || unsafe { create(py, Flavor::Function) })
        .map(|t| t.bind(py))
}

/// A new `native_function` of table operation `op`.
pub(super) fn new_function(py: Python<'_>, op: usize) -> PyResult<Bound<'_, PyAny>> {
    let tp = if OPS[op].printer.is_some() {
        print_function_type(py)?
    } else {
        function_type(py)?
    };
    alloc(py, tp, op, function_vectorcall)
}

/// Whether `obj` is a `native_method`.
pub(super) fn is_method(obj: &Bound<'_, PyAny>) -> bool {
    TYPE.get(obj.py())
        .is_some_and(|t| obj.get_type().is(t.bind(obj.py())))
}

/// Whether native descriptor/call slots still have their compiled behavior.
pub(super) fn default_slots(py: Python<'_>) -> bool {
    TYPE.get(py).is_some_and(|ty| unsafe {
        ffi::PyType_GetSlot(ty.bind(py).as_ptr().cast(), ffi::Py_tp_descr_get)
            == descr_get as *mut c_void
            && ffi::PyType_GetSlot(ty.bind(py).as_ptr().cast(), ffi::Py_tp_call)
                == ffi::PyVectorcall_Call as *mut c_void
    })
}

/// Immutable entry-point metadata; Python-visible name attributes are not trusted.
pub(super) fn operation(obj: &Bound<'_, PyAny>) -> Option<&'static bela_native::Op> {
    if !is_method(obj) {
        return None;
    }
    // SAFETY: exact type checked above, allocated by alloc with this Raw layout.
    let index = unsafe { (*(obj.as_ptr() as *const Raw)).op };
    OPS.get(index).copied()
}

/// The table operation of a `native_function` (a module-level function).
pub(super) fn function_operation(obj: &Bound<'_, PyAny>) -> Option<&'static bela_native::Op> {
    let py = obj.py();
    let t = obj.get_type();
    let is =
        |cell: &pyo3::sync::PyOnceLock<Py<PyType>>| cell.get(py).is_some_and(|c| t.is(c.bind(py)));
    if !is(&FUNCTION_TYPE) && !is(&PRINT_FUNCTION_TYPE) {
        return None;
    }
    // SAFETY: exact type checked above, allocated by alloc with this Raw layout.
    let index = unsafe { (*(obj.as_ptr() as *const Raw)).op };
    OPS.get(index).copied()
}

/// An ordinary table function with its genuine call transport still installed.
/// Print-function transports have additional behavior and are not inlined.
pub(super) fn inline_function_operation(
    obj: &Bound<'_, PyAny>,
) -> Option<&'static bela_native::Op> {
    let ty = FUNCTION_TYPE.get(obj.py())?;
    if !obj.get_type().is(ty.bind(obj.py()))
        || unsafe { ffi::PyType_GetSlot(ty.bind(obj.py()).as_type_ptr(), ffi::Py_tp_call) }
            != ffi::PyVectorcall_Call as *mut c_void
    {
        return None;
    }
    function_operation(obj)
}

/// A new `native_method` of table operation `op`.
/// Reuse a class's unchanged native descriptor when binding a captured body.
/// Static type dictionaries only: never invoke a caller's descriptor/metaclass.
/// A replacement cannot change the captured operation; it gets a fresh carrier.
pub(super) fn captured_function<'py>(
    py: Python<'py>,
    index: usize,
    receiver: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let op = OPS[index];
    if !op.staticmethod && !op.classmethod {
        let mro = super::record_profile::raw_mro(&receiver.get_type())?;
        for base in mro.iter() {
            let Some(dictionary) = super::type_watch::dictionary(&base) else {
                break;
            };
            if let Some(member) = dictionary
                .cast::<pyo3::types::PyDict>()?
                .get_item(op.short_name())?
            {
                if operation(&member).is_some_and(|actual| std::ptr::eq(actual, op)) {
                    return Ok(member);
                }
                break;
            }
        }
    }
    new(py, index)
}

pub(super) fn new(py: Python<'_>, op: usize) -> PyResult<Bound<'_, PyAny>> {
    // Select the table's raw host operator once at installation, rather
    // than reading OPS and dispatching through Fast on every tiny call.
    let free_module = super::codecs::free_module_plan(op)?;
    let call: ffi::vectorcallfunc = if free_module.is_some() {
        free_module_vectorcall
    } else {
        match OPS[op].fast {
            Some(Fast::SingleArgIdentity) => single_identity_vectorcall,
            Some(Fast::DomBinary(Arith::Add)) => binary_vectorcall::<0>,
            Some(Fast::DomBinary(Arith::Sub)) => binary_vectorcall::<1>,
            Some(Fast::DomBinary(Arith::Mul)) => binary_vectorcall::<2>,
            _ => vectorcall,
        }
    };
    let method = alloc(py, method_type(py)?, op, call)?;
    // SAFETY: freshly allocated exact descriptor; Copy callback metadata only.
    unsafe {
        (*method.as_ptr().cast::<Raw>()).free_module = free_module;
    }
    // Publication of a captured native bound method also comes through here,
    // without _native_install. CPython's method repr reads the function's
    // __qualname__; an uninitialized descriptor otherwise prints as "?".
    let operation = OPS[op];
    method.setattr("__name__", operation.short_name())?;
    method.setattr("__qualname__", operation.name)?;
    if let Some(owner) = operation.receiver
        && let Some(class) = super::classes::get(py, owner)?
    {
        let qualname = class.getattr("__qualname__")?.extract::<String>()?;
        method.setattr(
            "__qualname__",
            format!("{qualname}.{}", operation.short_name()),
        )?;
        method.setattr("__module__", class.getattr("__module__")?)?;
        method.setattr("__objclass__", class)?;
    }
    method.setattr(
        "__doc__",
        operation.documentation(crate::sympy_docs::sympy_doc),
    )?;
    Ok(method)
}

pub(super) fn retain_source_frame(
    method: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let op = operation(method).ok_or_else(|| {
        pyo3::exceptions::PyTypeError::new_err("Expected a native method descriptor")
    })?;
    static FUNCTION_TYPE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let py = source.py();
    let function_type = FUNCTION_TYPE.get_or_try_init(py, || {
        py.import("types")?
            .getattr("FunctionType")
            .map(Bound::unbind)
    })?;
    let plain_function = source.get_type().is(function_type.bind(py));
    if !plain_function || op.fast.is_some() || op.cacheit || op.classmethod || op.staticmethod {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "A source frame requires a plain Python transport and an uncached instance method",
        ));
    }
    // SAFETY: operation checked the exact descriptor type; the owned callable
    // is traversed and cleared with the descriptor's other Python references.
    unsafe {
        let raw = method.as_ptr().cast::<Raw>();
        let previous = (*raw).source_frame;
        (*raw).source_frame = source.clone().into_ptr();
        (*raw).vectorcall = Some(source_frame_vectorcall);
        ffi::Py_XDECREF(previous);
    }
    Ok(())
}

unsafe extern "C" fn source_frame_vectorcall(
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: usize,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: installed only after retaining a live callable on this descriptor;
    // CPython supplies the original positional/keyword vectorcall buffer.
    unsafe {
        let source = (*callable.cast::<Raw>()).source_frame;
        if source.is_null() {
            return vectorcall(callable, args, nargsf, kwnames);
        }
        ffi::PyObject_Vectorcall(source, args, nargsf, kwnames)
    }
}

fn alloc<'py>(
    py: Python<'py>,
    tp: &Bound<'py, PyType>,
    op: usize,
    call: ffi::vectorcallfunc,
) -> PyResult<Bound<'py, PyAny>> {
    // SAFETY: `tp` is the live `native_method` type; GenericAlloc zeroes
    // the instance, tracks it and takes a type reference.
    unsafe {
        let o = ffi::PyType_GenericAlloc(tp.as_ptr().cast(), 0);
        if o.is_null() {
            return Err(PyErr::fetch(py));
        }
        let raw = o.cast::<Raw>();
        (*raw).vectorcall = Some(call);
        (*raw).op = op;
        ptr::write(ptr::addr_of_mut!((*raw).free_module), None);
        Ok(Bound::from_owned_ptr(py, o))
    }
}

/// The table index of a `native_method`.
pub(super) fn op_of(o: *mut ffi::PyObject) -> usize {
    // SAFETY: only called on `native_method` instances.
    unsafe { (*o.cast::<Raw>()).op }
}

unsafe fn create(py: Python<'_>, flavor: Flavor) -> PyResult<Py<PyType>> {
    let function = flavor != Flavor::Method;
    let members = Box::leak(Box::new([
        ffi::PyMemberDef {
            name: c"__vectorcalloffset__".as_ptr(),
            type_code: ffi::Py_T_PYSSIZET,
            offset: offset_of!(Raw, vectorcall) as ffi::Py_ssize_t,
            flags: ffi::Py_READONLY,
            doc: ptr::null(),
        },
        ffi::PyMemberDef {
            name: c"__dictoffset__".as_ptr(),
            type_code: ffi::Py_T_PYSSIZET,
            offset: offset_of!(Raw, dict) as ffi::Py_ssize_t,
            flags: ffi::Py_READONLY,
            doc: ptr::null(),
        },
        ffi::PyMemberDef::default(),
    ]));
    let getset = Box::leak(Box::new([
        ffi::PyGetSetDef {
            name: c"__signature__".as_ptr(),
            get: Some(signature_get),
            set: None,
            doc: ptr::null(),
            closure: ptr::null_mut(),
        },
        ffi::PyGetSetDef {
            name: c"__dict__".as_ptr(),
            get: Some(ffi::PyObject_GenericGetDict),
            set: Some(ffi::PyObject_GenericSetDict),
            doc: ptr::null(),
            closure: ptr::null_mut(),
        },
        ffi::PyGetSetDef::default(),
    ]));
    let slot = |slot: c_int, pfunc: *mut c_void| ffi::PyType_Slot { slot, pfunc };
    let methods = Box::leak(Box::new([
        ffi::PyMethodDef {
            ml_name: c"__reduce__".as_ptr(),
            ml_meth: ffi::PyMethodDefPointer {
                PyCFunction: reduce,
            },
            ml_flags: ffi::METH_NOARGS,
            ml_doc: ptr::null(),
        },
        ffi::PyMethodDef::zeroed(),
    ]));
    let mut slots = vec![
        slot(ffi::Py_tp_dealloc, dealloc as *mut c_void),
        slot(ffi::Py_tp_traverse, traverse as *mut c_void),
        slot(ffi::Py_tp_clear, clear as *mut c_void),
        slot(ffi::Py_tp_call, ffi::PyVectorcall_Call as *mut c_void),
        slot(ffi::Py_tp_members, members.as_mut_ptr().cast()),
        slot(ffi::Py_tp_getset, getset.as_mut_ptr().cast()),
    ];
    // Immutable: CPython's attribute specialization (`LOAD_ATTR_METHOD_*`)
    // only caches descriptors whose type is immutable, so `obj.m(...)`
    // then skips the generic lookup (and, on a class with `__getattr__`
    // such as `Domain`, the bound method created per call).
    let mut flags = ffi::Py_TPFLAGS_DEFAULT
        | ffi::Py_TPFLAGS_HAVE_GC
        | ffi::Py_TPFLAGS_HAVE_VECTORCALL
        | ffi::Py_TPFLAGS_IMMUTABLETYPE;
    if flavor == Flavor::Function {
        // These objects project source Python functions. Do not leak the
        // private transport type's name in missing-attribute diagnostics.
        slots.push(slot(ffi::Py_tp_getattro, function_getattro as *mut c_void));
    }
    if function {
        slots.push(slot(ffi::Py_tp_methods, methods.as_mut_ptr().cast()));
        slots.push(slot(ffi::Py_tp_repr, repr as *mut c_void));
    } else {
        // A method: bound on attribute access, called with the receiver
        // first by `obj.m(...)` (the method-descriptor protocol).
        slots.push(slot(ffi::Py_tp_descr_get, descr_get as *mut c_void));
        flags |= ffi::Py_TPFLAGS_METHOD_DESCRIPTOR;
    }
    slots.push(slot(0, ptr::null_mut()));
    let slots = Box::leak(slots.into_boxed_slice());
    let spec = Box::leak(Box::new(ffi::PyType_Spec {
        name: match flavor {
            Flavor::Function => c"sympy_bela._sympy_bela.native_function".as_ptr(),
            Flavor::PrintFunction => c"sympy.printing.printer._PrintFunction".as_ptr(),
            Flavor::Method => c"sympy_bela._sympy_bela.native_method".as_ptr(),
        },
        basicsize: size_of::<Raw>() as c_int,
        itemsize: 0,
        flags: flags as std::ffi::c_uint,
        slots: slots.as_mut_ptr(),
    }));
    // SAFETY: the spec and its tables are leaked (static).
    let t = unsafe { ffi::PyType_FromSpec(spec) };
    if t.is_null() {
        return Err(PyErr::fetch(py));
    }
    // SAFETY: a new type object.
    let t = unsafe { Bound::from_owned_ptr(py, t) };
    Ok(t.cast_into::<PyType>()?.unbind())
}

unsafe extern "C" fn function_getattro(
    object: *mut ffi::PyObject,
    name: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    crate::host_attach(|py| {
        // SAFETY: CPython passes live objects to tp_getattro. Generic lookup
        // retains the function's metadata, instance dictionary and descriptors.
        let result = unsafe { ffi::PyObject_GenericGetAttr(object, name) };
        if !result.is_null() {
            return result;
        }
        let error = PyErr::fetch(py);
        let error = if error.is_instance_of::<pyo3::exceptions::PyAttributeError>(py) {
            let key = unsafe { Bound::from_borrowed_ptr(py, name) };
            match key.extract::<String>() {
                // __signature__ is a real descriptor that may raise a caller's
                // own AttributeError while resolving live defaults.
                Ok(key_text) if key_text != "__signature__" => {
                    let replacement = pyo3::exceptions::PyAttributeError::new_err(format!(
                        "'function' object has no attribute '{key_text}'"
                    ));
                    let value = replacement.value(py);
                    let object = unsafe { Bound::from_borrowed_ptr(py, object) };
                    match value
                        .setattr("name", &key)
                        .and_then(|_| value.setattr("obj", &object))
                    {
                        Ok(()) => replacement,
                        Err(error) => error,
                    }
                }
                _ => error,
            }
        } else {
            error
        };
        error.restore(py);
        ptr::null_mut()
    })
}

unsafe extern "C" fn dealloc(o: *mut ffi::PyObject) {
    // SAFETY: CPython deallocates a `native_method` of a heap type.
    unsafe {
        let tp = ffi::Py_TYPE(o);
        ffi::PyObject_GC_UnTrack(o.cast());
        clear(o);
        let free = ffi::PyType_GetSlot(tp, ffi::Py_tp_free);
        let free: ffi::freefunc = std::mem::transmute(free);
        free(o.cast());
        ffi::Py_DECREF(tp.cast());
    }
}

unsafe extern "C" fn traverse(
    o: *mut ffi::PyObject,
    visit: ffi::visitproc,
    arg: *mut c_void,
) -> c_int {
    // SAFETY: a live `native_method`; heap types visit their type.
    unsafe {
        let r = visit(ffi::Py_TYPE(o).cast(), arg);
        if r != 0 {
            return r;
        }
        let source = (*o.cast::<Raw>()).source_frame;
        if !source.is_null() {
            let r = visit(source, arg);
            if r != 0 {
                return r;
            }
        }
        let d = (*o.cast::<Raw>()).dict;
        if !d.is_null() {
            return visit(d, arg);
        }
    }
    0
}

unsafe extern "C" fn clear(o: *mut ffi::PyObject) -> c_int {
    // SAFETY: a live `native_method`.
    unsafe {
        let raw = o.cast::<Raw>();
        let source = (*raw).source_frame;
        (*raw).source_frame = ptr::null_mut();
        ffi::Py_XDECREF(source);
        let d = (*raw).dict;
        if !d.is_null() {
            (*raw).dict = ptr::null_mut();
            ffi::Py_DECREF(d);
        }
    }
    0
}

type MethodNew = unsafe extern "C" fn(*mut ffi::PyObject, *mut ffi::PyObject) -> *mut ffi::PyObject;

// Public CPython API, but not part of abi3. Resolve it optionally, keeping the
// genuine immutable MethodType constructor as the portable fallback.
fn method_new() -> Option<MethodNew> {
    static NEW: std::sync::OnceLock<Option<MethodNew>> = std::sync::OnceLock::new();
    *NEW.get_or_init(|| {
        let library = super::type_watch::process_library()?;
        // SAFETY: documented API/signature; the process library stays loaded.
        unsafe {
            library
                .get::<MethodNew>(b"PyMethod_New\0")
                .ok()
                .map(|symbol| *symbol)
        }
    })
}

static METHOD: PyOnceLock<Py<PyType>> = PyOnceLock::new();

/// Cold MethodType discovery uses Python code. A larger callback-free assembly
/// region must decline until that one-time metadata discovery is complete.
pub(super) fn binding_is_inert(py: Python<'_>) -> bool {
    method_new().is_some() || METHOD.get(py).is_some()
}

/// `__get__`: itself from the class, else bound to the receiver.
unsafe fn descr_get_body(
    py: Python<'_>,
    slf: *mut ffi::PyObject,
    obj: *mut ffi::PyObject,
    _cls: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    // SAFETY: `slf` is live; `obj` is live or NULL.
    if obj.is_null() || unsafe { obj == ffi::Py_None() } {
        if OPS[op_of(slf)].is_instance_protocol() {
            return Err(pyo3::exceptions::PyAttributeError::new_err(
                "instance protocol is unavailable on the class",
            ));
        }
        return Ok(unsafe { Bound::from_borrowed_ptr(py, slf) }.into_ptr());
    }
    let i = op_of(slf);
    if let Some(field) = OPS[i].instance_field {
        let instance = unsafe { Bound::from_borrowed_ptr(py, obj) };
        return super::record_field::read(&instance, field).map(Bound::into_ptr);
    }
    if super::literal_defaults(OPS[i]) && !OPS[i].borrow_objects {
        // A builtin method bound to the receiver: vectorcall, and its text
        // signature drops `$self`.
        let def = super::defs()[i] as *mut ffi::PyMethodDef;
        // SAFETY: `def` is leaked (static); `obj` is live.
        let f = unsafe { ffi::PyCMethod_New(def, obj, ptr::null_mut(), ptr::null_mut()) };
        if f.is_null() {
            return Err(PyErr::fetch(py));
        }
        return Ok(f);
    }
    if let Some(new) = method_new()
        && unsafe { ffi::PyCallable_Check(slf) } != 0
    {
        // MethodType's argument parser performs this callable check, then
        // invokes precisely PyMethod_New. Neither step calls Python code.
        let bound = unsafe { new(slf, obj) };
        if bound.is_null() {
            return Err(PyErr::fetch(py));
        }
        return Ok(bound);
    }
    // The genuine MethodType constructor, without a replaceable module
    // factory that could observe an unpublished receiver during A7 export.
    let method = METHOD.get_or_try_init(py, || {
        // abi3 has no PyMethod_New. Derive the genuine immutable MethodType
        // from a fresh plain function, not a replaceable types module binding.
        let locals = pyo3::types::PyDict::new(py);
        py.run(c"def _method_probe(): pass", None, Some(&locals))?;
        let probe = locals.get_item("_method_probe")?.expect("fresh function");
        let object = 0i32.into_pyobject(py)?;
        let bound = probe.call_method1("__get__", (&object, object.get_type()))?;
        Ok::<_, PyErr>(bound.get_type().unbind())
    })?;
    let (function, receiver) = unsafe {
        (
            Bound::from_borrowed_ptr(py, slf),
            Bound::from_borrowed_ptr(py, obj),
        )
    };
    Ok(method.bind(py).call1((function, receiver))?.into_ptr())
}

/// Bind a captured immutable table operation mechanically, without dispatching
/// through a replaceable descriptor __get__ on a private component candidate.
pub(super) fn bind_capture<'py>(
    py: Python<'py>,
    function: &Bound<'py, PyAny>,
    receiver: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let operation = operation(function)
        .ok_or_else(|| pyo3::exceptions::PyTypeError::new_err("not a native method"))?;
    if operation.instance_field.is_some() {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "cannot project a field as a captured method",
        ));
    }
    let pointer = unsafe {
        descr_get_body(
            py,
            function.as_ptr(),
            receiver.as_ptr(),
            std::ptr::null_mut(),
        )?
    };
    unsafe { Bound::from_owned_ptr_or_err(py, pointer) }
}

struct DescrGet;

impl MethodDef<descrgetfunc::Func> for DescrGet {
    const METH: descrgetfunc::Func = descr_get_body;
}

/// `tp_descr_get`: the common bindings (from the class: itself; to a
/// receiver, a builtin method when every default is a literal) with plain
/// C API calls, which cannot panic; the `MethodType` binding through PyO3's
/// trampoline ([`descr_get_body`]).
unsafe extern "C" fn descr_get(
    slf: *mut ffi::PyObject,
    obj: *mut ffi::PyObject,
    cls: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: CPython calls a descriptor's `__get__` attached, with a live
    // `slf` and a live or NULL `obj`.
    unsafe {
        if obj.is_null() || obj == ffi::Py_None() {
            if OPS[op_of(slf)].is_instance_protocol() {
                return descrgetfunc::<DescrGet>(slf, obj, cls);
            }
            ffi::Py_IncRef(slf);
            return slf;
        }
        let i = op_of(slf);
        if let Some(defs) = super::defs_ready()
            && super::literal_defaults(OPS[i])
            && !OPS[i].borrow_objects
        {
            let def = defs[i] as *mut ffi::PyMethodDef;
            // NULL with the exception set on failure, as the protocol wants.
            return ffi::PyCMethod_New(def, obj, ptr::null_mut(), ptr::null_mut());
        }
        descrgetfunc::<DescrGet>(slf, obj, cls)
    }
}

/// `inspect.signature`'s view: the descriptor's parameters, with SymPy's
/// default objects.
unsafe fn signature_body(
    py: Python<'_>,
    slf: *mut ffi::PyObject,
    _: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    Ok(super::signature(py, OPS[op_of(slf)])?.into_ptr())
}

struct SignatureGet;

impl MethodDef<binaryfunc::Func> for SignatureGet {
    const METH: binaryfunc::Func = signature_body;
}

unsafe extern "C" fn signature_get(slf: *mut ffi::PyObject, _: *mut c_void) -> *mut ffi::PyObject {
    // SAFETY: CPython calls a getter attached, with a live object.
    unsafe { binaryfunc::<SignatureGet>(slf, ptr::null_mut()) }
}

/// The call: the receiver first, as `Class.m(obj, ...)` and `obj.m(...)`
/// (the method-descriptor protocol) pass it.
unsafe fn vectorcall_body(
    py: Python<'_>,
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: ffi::Py_ssize_t,
    kwnames: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    let op = OPS[op_of(callable)];
    // SAFETY: the vectorcall convention.
    let nargs = unsafe { ffi::PyVectorcall_NARGS(nargsf as usize) } as usize;
    if nargs == 0 {
        // Let the shared binder report every missing parameter, or bind
        // an explicitly supplied `self=` in an unbound method call.
        // SAFETY: the caller's vectorcall argument buffer and keywords.
        return unsafe { super::call_op(py, op, None, args, 0, kwnames) }.map(Py::into_ptr);
    }
    // SAFETY: `args` holds `nargs` positional and `len(kwnames)` keyword
    // borrowed references; the first is the receiver.
    unsafe {
        let receiver = Bound::from_borrowed_ptr(py, *args);
        super::call_op(py, op, Some(receiver), args.add(1), nargs - 1, kwnames).map(Py::into_ptr)
    }
}

/// Codec for the owner-declared domain/index shape. Only exact integer ranks
/// which fit usize are borrowed; keyword/error/custom-index cases keep the
/// shared binder/kernel. All mathematical selection is the stored owner fn.
unsafe fn free_module_body(
    py: Python<'_>,
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: ffi::Py_ssize_t,
    kwnames: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    let nargs = unsafe { ffi::PyVectorcall_NARGS(nargsf as usize) } as usize;
    if kwnames.is_null() && nargs == 2 {
        let receiver = unsafe { Bound::from_borrowed_ptr(py, *args) };
        let rank = unsafe { Bound::from_borrowed_ptr(py, *args.add(1)) };
        if rank.is_exact_instance_of::<pyo3::types::PyInt>()
            && let Ok(domain) = receiver.cast::<crate::polys::domains::Domain>()
            && let Ok(rank) = rank.extract::<usize>()
        {
            let compute = unsafe { (*callable.cast::<Raw>()).free_module }
                .expect("installed free-module plan");
            return crate::panics::dispatch(|| {
                let module = compute(&domain.get().dom, rank).map_err(|e| super::error(py, e))?;
                crate::take_callback_error()?;
                Ok(crate::polys::agca::modules::wrap_module(py, module)?.into_ptr())
            });
        }
    }
    unsafe { vectorcall_body(py, callable, args, nargsf, kwnames) }
}
struct FreeModuleCall;
impl MethodDef<fastcall::Func> for FreeModuleCall {
    const METH: fastcall::Func = free_module_body;
}
unsafe extern "C" fn free_module_vectorcall(
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: usize,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // The standard PyO3 trampoline retains attachment, panic and error rules.
    unsafe { fastcall::<FreeModuleCall>(callable, args, nargsf as ffi::Py_ssize_t, kwnames) }
}

struct Call;

impl MethodDef<fastcall::Func> for Call {
    const METH: fastcall::Func = vectorcall_body;
}

unsafe extern "C" fn vectorcall(
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: usize,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: CPython's vectorcall, attached.
    unsafe {
        let op = OPS[op_of(callable)];
        if op.cacheit && kwnames.is_null() {
            // The receiver and the positional arguments.
            let n = ffi::PyVectorcall_NARGS(nargsf) as usize;
            // CPython may pass NULL `args` with no arguments.
            let positional: &[*mut ffi::PyObject] = if n == 0 {
                &[]
            } else {
                std::slice::from_raw_parts(args, n)
            };
            if let Some(r) =
                super::result_cache::get(op as *const bela_native::Op as usize, positional)
            {
                return r;
            }
        }
        if let Some(fast) = op.fast
            && kwnames.is_null()
        {
            // The receiver and the positional arguments.
            let n = ffi::PyVectorcall_NARGS(nargsf);
            if n >= 1
                && let Some(r) = super::fast::try_raw(fast, *args, args.add(1), n as usize - 1)
            {
                if op.cacheit && matches!(fast, bela_native::Fast::CoeffAdd(_)) && !r.is_null() {
                    let py = Python::assume_attached();
                    let value = Bound::from_borrowed_ptr(py, r);
                    super::result_cache::put(
                        py,
                        op as *const bela_native::Op as usize,
                        std::slice::from_raw_parts(args, n as usize),
                        &value,
                    );
                }
                return r;
            }
        }
        fastcall::<Call>(callable, args, nargsf as ffi::Py_ssize_t, kwnames)
    }
}

/// Retain the sole operand where the shared descriptor declares identity.
/// Other shapes still bind and execute the shared kernel.
unsafe extern "C" fn single_identity_vectorcall(
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: usize,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: CPython supplies live borrowed arguments while attached.
    unsafe {
        if kwnames.is_null() && ffi::PyVectorcall_NARGS(nargsf) == 1 {
            let value = *args;
            ffi::Py_IncRef(value);
            return value;
        }
        vectorcall(callable, args, nargsf, kwnames)
    }
}

/// The descriptor's host-operator shortcut. Only its exact positional
/// shape bypasses the shared binder; keywords and arity errors take the
/// ordinary descriptor path, preserving signatures and Python's protocol.
unsafe extern "C" fn binary_vectorcall<const KIND: u8>(
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: usize,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: CPython's vectorcall; the receiver is the first argument.
    unsafe {
        if kwnames.is_null() && ffi::PyVectorcall_NARGS(nargsf) == 3 {
            let (a, b) = (*args.add(1), *args.add(2));
            return match KIND {
                0 => ffi::PyNumber_Add(a, b),
                1 => ffi::PyNumber_Subtract(a, b),
                _ => ffi::PyNumber_Multiply(a, b),
            };
        }
        vectorcall(callable, args, nargsf, kwnames)
    }
}

/// A function's call: positional and keyword arguments only.
unsafe fn function_body(
    py: Python<'_>,
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: ffi::Py_ssize_t,
    kwnames: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    let op = OPS[op_of(callable)];
    // SAFETY: the vectorcall convention.
    unsafe {
        let nargs = ffi::PyVectorcall_NARGS(nargsf as usize) as usize;
        super::call_op(py, op, None, args, nargs, kwnames).map(Py::into_ptr)
    }
}

struct FunctionCall;

impl MethodDef<fastcall::Func> for FunctionCall {
    const METH: fastcall::Func = function_body;
}

unsafe extern "C" fn function_vectorcall(
    callable: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: usize,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: CPython's vectorcall, attached.
    unsafe { fastcall::<FunctionCall>(callable, args, nargsf as ffi::Py_ssize_t, kwnames) }
}

/// `__reduce__`: pickled by name (the module attribute).
unsafe extern "C" fn reduce(slf: *mut ffi::PyObject, _: *mut ffi::PyObject) -> *mut ffi::PyObject {
    let name = OPS[op_of(slf)].short_name();
    // SAFETY: attached; a new str.
    unsafe { ffi::PyUnicode_FromStringAndSize(name.as_ptr().cast(), name.len() as ffi::Py_ssize_t) }
}

/// `repr`: `<function name>`.
unsafe extern "C" fn repr(slf: *mut ffi::PyObject) -> *mut ffi::PyObject {
    let s = format!("<function {}>", OPS[op_of(slf)].short_name());
    // SAFETY: attached; a new str.
    unsafe { ffi::PyUnicode_FromStringAndSize(s.as_ptr().cast(), s.len() as ffi::Py_ssize_t) }
}
