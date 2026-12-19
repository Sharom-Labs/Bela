//! CPython primitives for the shared borrowed polynomial kernel.
use pyo3::{ffi, prelude::*};
use bela_native::DenseFast;
use bela_native_polys::borrowed_dense::{Host, Kernel};
use bela_polys::domain::Dom;

type Obj = *mut ffi::PyObject;
/// An exact `list` or `tuple`: its length.
unsafe fn seq_len(p: Obj) -> Option<isize> {
    // SAFETY: a live object.
    unsafe {
        if ffi::PyList_CheckExact(p) != 0 {
            Some(ffi::PyList_Size(p))
        } else if ffi::PyTuple_CheckExact(p) != 0 {
            Some(ffi::PyTuple_Size(p))
        } else {
            None
        }
    }
}

/// Item `i` (in range) of an exact `list` or `tuple`, borrowed.
unsafe fn item(p: Obj, i: isize) -> Obj {
    // SAFETY: the caller checked the kind and the index.
    unsafe {
        if ffi::PyList_CheckExact(p) != 0 {
            ffi::PyList_GetItem(p, i)
        } else {
            ffi::PyTuple_GetItem(p, i)
        }
    }
}

/// Item `i` of an exact `list` or `tuple` as a new reference, checked
/// against its current length (Python code run meanwhile may have
/// shortened a list): NULL with Python's `IndexError` past its end.
unsafe fn get(p: Obj, i: isize) -> Obj {
    // SAFETY: a live sequence.
    unsafe {
        if i >= seq_len(p).unwrap_or(0) {
            ffi::PyErr_SetString(ffi::PyExc_IndexError, c"list index out of range".as_ptr());
            return std::ptr::null_mut();
        }
        let x = item(p, i);
        ffi::Py_IncRef(x);
        x
    }
}

/// Read the platform C integer used for exact host sequence levels.
unsafe fn level_word(p: Obj) -> Option<i64> {
    // SAFETY: a live object.
    unsafe {
        if ffi::PyLong_CheckExact(p) == 0 {
            return None;
        }
        let u = ffi::PyLong_AsLong(p);
        if u == -1 && !ffi::PyErr_Occurred().is_null() {
            // Only exact ints reach this conversion. An out-of-word-range
            // value belongs to the generic kernel, with no pending error.
            ffi::PyErr_Clear();
            return None;
        }
        // C long is 32 bits on Windows and on 32-bit Unix targets.
        #[cfg(any(windows, target_pointer_width = "32"))]
        let u = i64::from(u);
        Some(u)
    }
}

/// The value of an exact `int` that fits a machine word.
unsafe fn small_int(p: Obj) -> Option<i64> {
    // SAFETY: a live object.
    unsafe {
        if ffi::PyLong_CheckExact(p) == 0 {
            return None;
        }
        let mut overflow = 0;
        let v = ffi::PyLong_AsLongLongAndOverflow(p, &mut overflow);
        (overflow == 0).then_some(v)
    }
}

/// SymPy's `ninf` (the kernel's object).
unsafe fn ninf() -> Obj {
    // SAFETY: attached (the vectorcall's contract).
    unsafe {
        let py = Python::assume_attached();
        let x = crate::polys::conv::ninf(py).as_ptr();
        ffi::Py_IncRef(x);
        x
    }
}

/// `f[i:]` of an exact `list` or `tuple` of length `n`.
unsafe fn tail(f: Obj, i: isize, n: isize) -> Obj {
    // SAFETY: a live sequence.
    unsafe {
        if ffi::PyList_CheckExact(f) != 0 {
            ffi::PyList_GetSlice(f, i, n)
        } else {
            ffi::PyTuple_GetSlice(f, i, n)
        }
    }
}

struct PythonDense;

// SAFETY: vectorcall enters attached and the kernel keeps all input and
// coefficient references live across host callbacks.
unsafe impl Host for PythonDense {
    type Object = Obj;
    #[inline]
    fn null() -> Obj {
        std::ptr::null_mut()
    }
    #[inline]
    unsafe fn seq_len(p: Obj) -> Option<isize> {
        unsafe { seq_len(p) }
    }
    #[inline]
    unsafe fn borrowed_item(p: Obj, i: isize) -> Obj {
        unsafe { item(p, i) }
    }
    #[inline]
    unsafe fn owned_item(p: Obj, i: isize) -> Obj {
        unsafe { get(p, i) }
    }
    #[inline]
    unsafe fn slice(p: Obj, a: isize, b: isize) -> Obj {
        unsafe { tail(p, a, b) }
    }
    #[inline]
    unsafe fn ninf() -> Obj {
        unsafe { ninf() }
    }
    #[inline]
    unsafe fn integer_domain(p: Obj) -> Option<bool> {
        let arg = unsafe { Bound::from_borrowed_ptr(Python::assume_attached(), p) };
        match crate::polys::domains::plain_dom(&arg) {
            Some(Dom::ZZ) => Some(true),
            Some(Dom::QQ) => Some(false),
            _ => None,
        }
    }
    #[inline]
    unsafe fn domain_zero(p: Obj) -> Obj {
        unsafe { ffi::PyObject_GetAttrString(p, c"zero".as_ptr()) }
    }
    #[inline]
    unsafe fn is_list(p: Obj) -> bool {
        unsafe { ffi::PyList_CheckExact(p) != 0 }
    }
    #[inline]
    unsafe fn tuple_len(p: Obj) -> Option<isize> {
        unsafe { (ffi::PyTuple_CheckExact(p) != 0).then(|| ffi::PyTuple_Size(p)) }
    }
    #[inline]
    unsafe fn tuple(n: isize) -> Obj {
        unsafe { ffi::PyTuple_New(n) }
    }
    #[inline]
    unsafe fn set_tuple_item(p: Obj, i: isize, v: Obj) {
        unsafe { ffi::PyTuple_SetItem(p, i, v) };
    }
    #[inline]
    unsafe fn greater(a: Obj, b: Obj) -> i32 {
        unsafe { ffi::PyObject_RichCompareBool(a, b, ffi::Py_GT) }
    }
    #[inline]
    unsafe fn is_int(p: Obj) -> bool {
        unsafe { ffi::PyLong_CheckExact(p) != 0 }
    }
    #[inline]
    unsafe fn level_word(p: Obj) -> Option<i64> {
        unsafe { level_word(p) }
    }
    #[inline]
    unsafe fn small_int(p: Obj) -> Option<i64> {
        unsafe { small_int(p) }
    }
    #[inline]
    unsafe fn less_equal(a: Obj, b: Obj) -> i32 {
        unsafe { ffi::PyObject_RichCompareBool(a, b, ffi::Py_LE) }
    }
    #[inline]
    unsafe fn set_list_item(p: Obj, i: isize, v: Obj) {
        unsafe { ffi::PyList_SetItem(p, i, v) };
    }
    #[inline]
    unsafe fn retain(p: Obj) {
        unsafe { ffi::Py_IncRef(p) }
    }
    #[inline]
    unsafe fn release(p: Obj) {
        unsafe { ffi::Py_DecRef(p) }
    }
    #[inline]
    unsafe fn word(n: isize) -> Obj {
        unsafe { ffi::PyLong_FromSsize_t(n) }
    }
    #[inline]
    unsafe fn integer(n: i64) -> Obj {
        unsafe { ffi::PyLong_FromLongLong(n) }
    }
    #[inline]
    unsafe fn none() -> Obj {
        unsafe { ffi::Py_None() }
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
    unsafe fn truth(p: Obj) -> i32 {
        unsafe { ffi::PyObject_IsTrue(p) }
    }
    #[inline]
    unsafe fn not(p: Obj) -> i32 {
        unsafe { ffi::PyObject_Not(p) }
    }
    #[inline]
    unsafe fn list(n: isize) -> Obj {
        unsafe { ffi::PyList_New(n) }
    }
    #[inline]
    unsafe fn add(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_Add(a, b) }
    }
    #[inline]
    unsafe fn sub(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_Subtract(a, b) }
    }
    #[inline]
    unsafe fn neg(a: Obj) -> Obj {
        unsafe { ffi::PyNumber_Negative(a) }
    }
    #[inline]
    unsafe fn mul(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_Multiply(a, b) }
    }
    #[inline]
    unsafe fn floor_div(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_FloorDivide(a, b) }
    }
    #[inline]
    unsafe fn imul(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_InPlaceMultiply(a, b) }
    }
    #[inline]
    unsafe fn iadd(a: Obj, b: Obj) -> Obj {
        unsafe { ffi::PyNumber_InPlaceAdd(a, b) }
    }
    #[inline]
    unsafe fn dict() -> Obj {
        unsafe { ffi::PyDict_New() }
    }
    #[inline]
    unsafe fn set_dict_item(d: Obj, k: Obj, v: Obj) -> i32 {
        unsafe { ffi::PyDict_SetItem(d, k, v) }
    }
}

/// The arguments are live borrowed references supplied by vectorcall.
#[inline(always)]
pub(super) unsafe fn try_dense(fast: DenseFast, args: *const Obj, nargs: usize) -> Option<Obj> {
    // SAFETY: the caller holds the arguments and has attached to Python.
    unsafe { Kernel::<PythonDense>::run(fast, args, nargs) }
}
