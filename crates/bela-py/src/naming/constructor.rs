//! Immutable constructor names with native call/reduction slots.
//!
//! Only strings (and a tuple of strings for a nested path) are owned. The
//! layout is ours, not CPython's: allocation, type creation and calls all use
//! the stable ABI. In particular, no class/module/instance is hidden from GC.

use pyo3::ffi;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyString, PyTuple};

use super::pickle::load_module;

#[repr(C)]
struct Constructor {
    head: ffi::PyObject,
    vectorcall: Option<ffi::vectorcallfunc>,
    module: *mut ffi::PyObject,
    path: *mut ffi::PyObject,
    name: *mut ffi::PyObject,
    nested: *mut ffi::PyObject,
    weaklist: *mut ffi::PyObject,
    new: bool,
}

// These raw slots do no fallible Rust work and cannot unwind. CPython invokes
// them attached, with a live instance of our non-subclassable type.
unsafe extern "C" fn reduce(
    obj: *mut ffi::PyObject,
    _arg: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: only our type's descriptors install this slot. Its immutable
    // name is initialized before publication and remains live with obj.
    unsafe {
        let name = (*obj.cast::<Constructor>()).name;
        ffi::Py_INCREF(name);
        name
    }
}

unsafe extern "C" fn dealloc(obj: *mut ffi::PyObject) {
    // SAFETY: GenericAlloc allocated our non-GC, fixed-sized heap instance.
    // Only owned strings/tuple-of-strings are released; null fields are safe
    // if allocation failed before publication. GenericAlloc retains the heap
    // type, so release that reference after freeing the instance.
    unsafe {
        let cls = ffi::Py_TYPE(obj);
        // The documented __weaklistoffset__ member below gives CPython sole
        // ownership of this initially-null weak list. Clear it before releasing
        // any fields: callbacks may inspect the registry, but cannot resurrect
        // obj (its weakrefs already return None). No strong edge is hidden here.
        ffi::PyObject_ClearWeakRefs(obj);
        let data = &*obj.cast::<Constructor>();
        ffi::Py_XDECREF(data.module);
        ffi::Py_XDECREF(data.path);
        ffi::Py_XDECREF(data.name);
        ffi::Py_XDECREF(data.nested);
        ffi::PyObject_Free(obj.cast());
        ffi::Py_DECREF(cls.cast());
    }
}

unsafe extern "C" fn no_new(
    _cls: *mut ffi::PyTypeObject,
    _args: *mut ffi::PyObject,
    _kwargs: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: static error strings and the interpreter's live exception type.
    unsafe {
        ffi::PyErr_SetString(
            ffi::PyExc_TypeError,
            c"constructor metadata is internal".as_ptr(),
        );
    }
    std::ptr::null_mut()
}

unsafe fn call(
    py: Python<'_>,
    obj: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargs: ffi::Py_ssize_t,
    kwnames: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    // SAFETY: only our non-subclassable type installs this vectorcall. Its
    // owner and CPython's argument array remain live throughout this call.
    let data = unsafe { &*obj.cast::<Constructor>() };
    if !kwnames.is_null() && unsafe { ffi::PyTuple_Size(kwnames) } != 0 {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "constructor metadata accepts positional arguments only",
        ));
    }
    // SAFETY: the factory accepts only immutable Python strings and an
    // optional tuple of strings, and exposes no setters or instance dict.
    let module = unsafe { Borrowed::from_ptr(py, data.module).cast_unchecked::<PyString>() };
    let mut cls = load_module(py, &module)?;
    if data.nested.is_null() {
        let path = unsafe { Borrowed::from_ptr(py, data.path).cast_unchecked::<PyString>() };
        cls = cls.getattr(path)?;
    } else {
        let parts = unsafe { Borrowed::from_ptr(py, data.nested).cast_unchecked::<PyTuple>() };
        for part in parts.iter_borrowed() {
            cls = cls.getattr(part.cast::<PyString>()?)?;
        }
    }
    // Call the current constructor, never a cached class/function. Vectorcall
    // forwards nonempty argument arrays without building intermediate tuples.
    let result = unsafe {
        if data.new {
            let name = pyo3::intern!(py, "__new__");
            if nargs == 0 {
                let all = [cls.as_ptr(), cls.as_ptr()];
                ffi::PyObject_VectorcallMethod(name.as_ptr(), all.as_ptr(), 2, std::ptr::null_mut())
            } else {
                let mut all = Vec::with_capacity(nargs as usize + 2);
                all.extend([cls.as_ptr(), cls.as_ptr()]);
                for i in 0..nargs as usize {
                    all.push(*args.add(i));
                }
                ffi::PyObject_VectorcallMethod(
                    name.as_ptr(),
                    all.as_ptr(),
                    all.len(),
                    std::ptr::null_mut(),
                )
            }
        } else {
            ffi::PyObject_Vectorcall(cls.as_ptr(), args, nargs as usize, std::ptr::null_mut())
        }
    };
    // SAFETY: both stable-ABI call APIs return an owned result or set an error.
    unsafe { Bound::from_owned_ptr_or_err(py, result) }.map(Bound::into_ptr)
}

unsafe extern "C" fn vectorcall(
    obj: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargsf: usize,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    // SAFETY: CPython supplies a valid vectorcall array. Strip its offset flag
    // before entering the PyO3 trampoline, which handles errors and panics.
    unsafe {
        pyo3::get_trampoline_function!(fastcall_cfunction_with_keywords, call)(
            obj,
            args,
            ffi::PyVectorcall_NARGS(nargsf),
            kwnames,
        )
    }
}

struct Methods([ffi::PyMethodDef; 3]);
struct Members([ffi::PyMemberDef; 4]);

// SAFETY: CPython only reads these static definitions. All pointer fields
// refer to static strings/code, never to Python objects or temporary buffers.
unsafe impl Sync for Methods {}
unsafe impl Sync for Members {}

static METHODS: Methods = Methods([
    ffi::PyMethodDef {
        ml_name: c"__reduce_ex__".as_ptr(),
        ml_meth: ffi::PyMethodDefPointer {
            PyCFunction: reduce,
        },
        ml_flags: ffi::METH_O,
        ml_doc: std::ptr::null(),
    },
    ffi::PyMethodDef {
        ml_name: c"__reduce__".as_ptr(),
        ml_meth: ffi::PyMethodDefPointer {
            PyCFunction: reduce,
        },
        ml_flags: ffi::METH_NOARGS,
        ml_doc: std::ptr::null(),
    },
    ffi::PyMethodDef::zeroed(),
]);

static MEMBERS: Members = Members([
    // The documented PyType_FromSpec member configures vectorcall through the
    // stable ABI, without accessing CPython's private type layout.
    ffi::PyMemberDef {
        name: c"__vectorcalloffset__".as_ptr(),
        type_code: ffi::Py_T_PYSSIZET,
        offset: std::mem::offset_of!(Constructor, vectorcall) as ffi::Py_ssize_t,
        flags: ffi::Py_READONLY,
        doc: std::ptr::null(),
    },
    // PyType_FromSpec recognizes this special read-only offset member on
    // every supported stable ABI (3.12+). We never read/write the weak list
    // ourselves, and never access PyTypeObject's private layout.
    ffi::PyMemberDef {
        name: c"__weaklistoffset__".as_ptr(),
        type_code: ffi::Py_T_PYSSIZET,
        offset: std::mem::offset_of!(Constructor, weaklist) as ffi::Py_ssize_t,
        flags: ffi::Py_READONLY,
        doc: std::ptr::null(),
    },
    ffi::PyMemberDef {
        name: c"__qualname__".as_ptr(),
        type_code: ffi::Py_T_OBJECT_EX,
        offset: std::mem::offset_of!(Constructor, name) as ffi::Py_ssize_t,
        flags: ffi::Py_READONLY,
        doc: std::ptr::null(),
    },
    ffi::PyMemberDef {
        name: std::ptr::null(),
        type_code: 0,
        offset: 0,
        flags: 0,
        doc: std::ptr::null(),
    },
]);

pub(super) fn class(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static CLASS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    CLASS
        .get_or_try_init(py, || {
            let mut slots = [
                ffi::PyType_Slot {
                    slot: ffi::Py_tp_call,
                    pfunc: ffi::PyVectorcall_Call as *mut _,
                },
                ffi::PyType_Slot {
                    slot: ffi::Py_tp_dealloc,
                    pfunc: dealloc as *mut _,
                },
                ffi::PyType_Slot {
                    slot: ffi::Py_tp_new,
                    pfunc: no_new as *mut _,
                },
                ffi::PyType_Slot {
                    slot: ffi::Py_tp_methods,
                    pfunc: METHODS.0.as_ptr().cast_mut().cast(),
                },
                ffi::PyType_Slot {
                    slot: ffi::Py_tp_members,
                    pfunc: MEMBERS.0.as_ptr().cast_mut().cast(),
                },
                ffi::PyType_Slot {
                    slot: 0,
                    pfunc: std::ptr::null_mut(),
                },
            ];
            let mut spec = ffi::PyType_Spec {
                name: c"sympy_bela._sympy_bela.naming.NativeConstructor".as_ptr(),
                basicsize: std::mem::size_of::<Constructor>() as i32,
                itemsize: 0,
                flags: (ffi::Py_TPFLAGS_DEFAULT
                    | ffi::Py_TPFLAGS_IMMUTABLETYPE
                    | ffi::Py_TPFLAGS_HAVE_VECTORCALL) as u32,
                slots: slots.as_mut_ptr(),
            };
            // SAFETY: spec/slots are copied by the stable API; referenced member
            // and method definitions have static lifetime. There is no GC flag,
            // subclassing, instance dictionary or Python constructor. The weak
            // list is initialized by GenericAlloc and cleared in dealloc.
            unsafe { Bound::from_owned_ptr_or_err(py, ffi::PyType_FromSpec(&mut spec)) }
                .map(Bound::unbind)
        })
        .map(|cls| cls.bind(py).clone())
}

/// The unbound native descriptor avoids allocating a bound reduction method
/// or a Rust argument-parsing wrapper for each global helper in a pickle.
/// Only our internal metadata type is registered, never another user/builtin
/// type. The descriptor validates its owner before entering the native slot.
fn install_reducer(py: Python<'_>) -> PyResult<()> {
    static INSTALLED: PyOnceLock<()> = PyOnceLock::new();
    INSTALLED.get_or_try_init(py, || {
        let table = py.import("copyreg")?.getattr("dispatch_table")?;
        let cls = class(py)?;
        if !table.contains(&cls)? {
            let reducer = cls.getattr("__reduce__")?;
            table.set_item(cls, reducer)?;
        }
        Ok::<_, PyErr>(())
    })?;
    Ok(())
}

pub(super) fn make<'py>(
    py: Python<'py>,
    module: &str,
    path: &str,
    name: &str,
    new: bool,
) -> PyResult<Bound<'py, PyAny>> {
    // Public interning is mortal: retired helpers release these names. Shared
    // module/class dictionary keys avoid repeated content comparisons on calls.
    let module = PyString::intern(py, module);
    let path_string = PyString::intern(py, path);
    let name = PyString::intern(py, name);
    let nested = if path.contains('.') {
        Some(PyTuple::new(
            py,
            path.split('.')
                .map(|part| PyString::intern(py, part))
                .collect::<Vec<_>>(),
        )?)
    } else {
        None
    };
    let cls = class(py)?;
    install_reducer(py)?;
    // SAFETY: this exact type has our fixed layout and the generic non-GC
    // allocator. Its trailing fields start zeroed. Transfer only owned strings
    // and an immutable tuple of strings, then publish the fully initialized obj.
    let obj = unsafe {
        Bound::from_owned_ptr_or_err(py, ffi::PyType_GenericAlloc(cls.as_ptr().cast(), 0))?
    };
    unsafe {
        let data = &mut *obj.as_ptr().cast::<Constructor>();
        data.vectorcall = Some(vectorcall);
        data.module = module.into_ptr();
        data.path = path_string.into_ptr();
        data.name = name.into_ptr();
        data.nested = nested.map_or(std::ptr::null_mut(), Bound::into_ptr);
        data.new = new;
    }
    Ok(obj)
}
