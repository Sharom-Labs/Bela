//! The results of `cacheit` operations ([`bela_native::Op::cacheit`]), as
//! SymPy's `@cacheit` keeps them: a repeated call with the same arguments
//! returns the same result object (`(x + y + 3).as_coeff_add(x)` answers
//! with the tuple it built the first time).
//!
//! Keyed by the operation and the identities of the receiver and of at
//! most two positional arguments (or an empty free-function key), all native expression objects
//! (immutable; an entry holds them, so an identity stays theirs), with no
//! keywords. SymPy's cache is keyed by equality: an equal argument that
//! is another object misses here and computes the same result. A
//! direct-mapped table: a colliding call replaces the slot. It is emptied
//! by `clear_cache()` (and `live_nodes()`), and a change of the engine's
//! memo epoch (a global parameter set) invalidates it.

use std::sync::Mutex;

use pyo3::ffi;
use pyo3::prelude::*;

const SLOTS: usize = 256;
/// The most positional arguments (after the receiver) a key holds.
const MAX_ARGS: usize = 2;

struct Entry {
    op: usize,
    n: usize,
    /// The receiver and the arguments (held: the identities stay theirs).
    key: [Option<Py<PyAny>>; MAX_ARGS + 1],
    result: Py<PyAny>,
}

struct Table {
    epoch: u64,
    slots: Vec<Option<Entry>>,
}

static TABLE: Mutex<Table> = Mutex::new(Table {
    epoch: 0,
    slots: Vec::new(),
});

fn slot_of(op: usize, ptrs: &[*mut ffi::PyObject]) -> usize {
    let mut h = (op as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for &p in ptrs {
        h = (h ^ (p as u64 >> 4)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    (h >> 56) as usize % SLOTS
}

/// Whether every key object is a native expression.
///
/// # Safety
/// Attached; live pointers.
unsafe fn all_exprs(py: Python<'_>, ptrs: &[*mut ffi::PyObject]) -> bool {
    let t = <crate::PyExpr as pyo3::PyTypeInfo>::type_object_raw(py);
    // SAFETY: the caller's contract.
    ptrs.iter()
        .all(|&p| unsafe { ffi::PyObject_TypeCheck(p, t) } != 0)
}

/// The cached result of `op` on `ptrs` (the receiver first), a new
/// reference; None on a miss.
///
/// # Safety
/// Attached; `ptrs` are live borrowed references.
pub(super) unsafe fn get(op: usize, ptrs: &[*mut ffi::PyObject]) -> Option<*mut ffi::PyObject> {
    if ptrs.len() > MAX_ARGS + 1 {
        return None;
    }
    let table = TABLE.lock().ok()?;
    if table.slots.is_empty() || table.epoch != bela_core::memo_epoch() {
        return None;
    }
    let e = table.slots[slot_of(op, ptrs)].as_ref()?;
    let hit = e.op == op
        && e.n == ptrs.len()
        && e.key
            .iter()
            .zip(ptrs)
            .all(|(k, &p)| k.as_ref().is_some_and(|k| k.as_ptr() == p));
    if !hit {
        return None;
    }
    let r = e.result.as_ptr();
    // SAFETY: attached; the entry holds `r`.
    unsafe { ffi::Py_IncRef(r) };
    Some(r)
}

/// Remember `result` of `op` on `ptrs` (the receiver first) when they are
/// native expressions.
///
/// # Safety
/// Attached; `ptrs` are live borrowed references.
pub(super) unsafe fn put(
    py: Python<'_>,
    op: usize,
    ptrs: &[*mut ffi::PyObject],
    result: &Bound<'_, PyAny>,
) {
    // SAFETY: the caller's contract.
    if ptrs.len() > MAX_ARGS + 1 || !unsafe { all_exprs(py, ptrs) } {
        return;
    }
    let mut key: [Option<Py<PyAny>>; MAX_ARGS + 1] = Default::default();
    for (k, &p) in key.iter_mut().zip(ptrs) {
        // SAFETY: a live borrowed reference.
        *k = Some(unsafe { Bound::from_borrowed_ptr(py, p) }.unbind());
    }
    let entry = Entry {
        op,
        n: ptrs.len(),
        key,
        result: result.clone().unbind(),
    };
    let old = {
        let Ok(mut table) = TABLE.lock() else {
            return;
        };
        let epoch = bela_core::memo_epoch();
        let stale = if table.epoch != epoch || table.slots.is_empty() {
            table.epoch = epoch;
            std::mem::replace(&mut table.slots, (0..SLOTS).map(|_| None).collect())
        } else {
            Vec::new()
        };
        let i = slot_of(op, ptrs);
        let replaced = table.slots[i].replace(entry);
        (stale, replaced)
    };
    // The replaced objects are released outside the lock (their
    // deallocation may run Python code).
    drop(old);
}

/// Empty the table (`clear_cache()`, `live_nodes()`).
pub(crate) fn clear() {
    let old = match TABLE.lock() {
        Ok(mut t) => std::mem::take(&mut t.slots),
        Err(p) => std::mem::take(&mut p.into_inner().slots),
    };
    drop(old);
}
