//! CPython primitives for the borrowed DPLL kernel and the retained
//! And/Or wrapper argset codec.
use pyo3::ffi;
use pyo3::prelude::*;
use bela_core::{Compound, Node};
use bela_native::SetFast;
use bela_native::borrowed_dpll::{Host, Kernel};

type Obj = *mut ffi::PyObject;

/// `f(x)` of a new reference `x` (NULL passed on), which it releases.
unsafe fn with(x: Obj, f: impl FnOnce(Obj) -> Obj) -> Obj {
    if x.is_null() {
        return x;
    }
    let r = f(x);
    // SAFETY: our reference.
    unsafe { ffi::Py_DecRef(x) };
    r
}

/// `cls.make_args(e)` for `cls` `And` (`and`) or `Or` of an expression:
/// the kept `_argset` of an instance, else `frozenset((e,))` (`sympify(e)
/// is e`). None for another object (the kernel sympifies it).
pub(super) unsafe fn make_args(and: bool, arg: Obj) -> Option<Obj> {
    // SAFETY: called attached with a live borrowed `arg`.
    unsafe {
        let py = Python::assume_attached();
        let b = Bound::from_borrowed_ptr(py, arg);
        let w = b.cast::<crate::PyExpr>().ok()?;
        let kind = if and { Compound::And } else { Compound::Or };
        match w.get().inner.node() {
            Node::Compound(k, _) if *k == kind => {
                Some(match crate::wrappers::argset_of(py, w.get()) {
                    Ok(s) => s.into_ptr(),
                    Err(e) => {
                        e.restore(py);
                        std::ptr::null_mut()
                    }
                })
            }
            // A host subclass may be an `And`: the kernel asks the host.
            Node::Opaque(..) => None,
            _ => {
                let t = ffi::PyTuple_Pack(1, arg);
                Some(with(t, |t| ffi::PyFrozenSet_New(t)))
            }
        }
    }
}

struct PythonSets;

// SAFETY: vectorcall enters attached and the kernel keeps all objects live
// across callbacks.
unsafe impl Host for PythonSets {
    type Object = Obj;
    #[inline]
    fn null() -> Obj {
        std::ptr::null_mut()
    }
    #[inline]
    unsafe fn is_list(p: Obj) -> bool {
        unsafe { ffi::PyList_CheckExact(p) != 0 }
    }
    #[inline]
    unsafe fn is_tuple(p: Obj) -> bool {
        unsafe { ffi::PyTuple_CheckExact(p) != 0 }
    }
    #[inline]
    unsafe fn is_set(p: Obj) -> bool {
        unsafe { ffi::PyAnySet_Check(p) != 0 }
    }
    #[inline]
    unsafe fn error_pending() -> bool {
        unsafe { !ffi::PyErr_Occurred().is_null() }
    }
    #[inline]
    unsafe fn empty_set() -> Obj {
        unsafe { ffi::PySet_New(std::ptr::null_mut()) }
    }
    #[inline]
    unsafe fn empty_list() -> Obj {
        unsafe { ffi::PyList_New(0) }
    }
    #[inline]
    unsafe fn pair(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyTuple_Pack(2, a, b) }
    }
    #[inline]
    unsafe fn release(p: Obj) {
        unsafe { ffi::Py_DecRef(p) }
    }
    #[inline]
    unsafe fn retain(p: Obj) {
        unsafe { ffi::Py_IncRef(p) }
    }
    #[inline]
    unsafe fn neg(p: Obj) -> Obj {
        unsafe { ffi::PyNumber_Negative(p) }
    }
    #[inline]
    unsafe fn set_add(p: Obj, v: Obj) -> i32 {
        unsafe { ffi::PySet_Add(p, v) }
    }
    #[inline]
    unsafe fn list_len(p: Obj) -> isize {
        unsafe { ffi::PyList_Size(p) }
    }
    #[inline]
    unsafe fn tuple_len(p: Obj) -> isize {
        unsafe { ffi::PyTuple_Size(p) }
    }
    #[inline]
    unsafe fn list_item(p: Obj, i: isize) -> Obj {
        unsafe { ffi::PyList_GetItem(p, i) }
    }
    #[inline]
    unsafe fn tuple_item(p: Obj, i: isize) -> Obj {
        unsafe { ffi::PyTuple_GetItem(p, i) }
    }
    #[inline]
    unsafe fn contains(p: Obj, v: Obj) -> i32 {
        unsafe { ffi::PySequence_Contains(p, v) }
    }
    #[inline]
    unsafe fn sub(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_Subtract(a, b) }
    }
    #[inline]
    unsafe fn append(p: Obj, v: Obj) -> i32 {
        unsafe { ffi::PyList_Append(p, v) }
    }
    #[inline]
    unsafe fn true_value() -> Obj {
        unsafe { ffi::Py_True() }
    }
    #[inline]
    unsafe fn false_value() -> Obj {
        unsafe { ffi::Py_False() }
    }
    #[inline]
    unsafe fn none() -> Obj {
        unsafe { ffi::Py_None() }
    }
    #[inline]
    unsafe fn iter(p: Obj) -> Obj {
        unsafe { ffi::PyObject_GetIter(p) }
    }
    #[inline]
    unsafe fn next(it: Obj) -> Obj {
        unsafe { ffi::PyIter_Next(it) }
    }
    #[inline]
    unsafe fn sequence_len(p: Obj) -> isize {
        unsafe { ffi::PySequence_Size(p) }
    }
    #[inline]
    unsafe fn owned_item(p: Obj, i: isize) -> Obj {
        unsafe { ffi::PySequence_GetItem(p, i) }
    }
    #[inline]
    unsafe fn clear_error() {
        unsafe { ffi::PyErr_Clear() }
    }
    #[inline]
    unsafe fn join(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_InPlaceOr(a, b) }
    }
    #[inline]
    unsafe fn intersect(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_And(a, b) }
    }
    #[inline]
    unsafe fn set_contains(p: Obj, v: Obj) -> i32 {
        unsafe { ffi::PySet_Contains(p, v) }
    }
}

/// The arguments are live borrowed references supplied by vectorcall.
#[inline(always)]
pub(super) unsafe fn try_sets(fast: SetFast, args: *const Obj, nargs: usize) -> Option<Obj> {
    if nargs != 2 {
        return None;
    }
    // SAFETY: the caller holds the arguments and has attached to Python.
    unsafe { Kernel::<PythonSets>::run(fast, *args, *args.add(1)) }
}
