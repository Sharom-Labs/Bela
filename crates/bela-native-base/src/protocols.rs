//! Opt-in protocol tables for engine-owned objects
//! (`docs/design/general-capabilities.md`, contract A1).
//!
//! A payload created with [`crate::shared::Shared::with_protocols`] carries a
//! static table; one created with `Shared::new` carries none and every
//! adapter keeps its existing per-type code for it. Each adapter consults
//! the table first, field by field: an absent field falls through to the
//! legacy code, so opting in is per payload and per protocol. The table is
//! internal to Rust (not a C ABI, not a plugin API). Protocol functions
//! follow the shared-state rule: no state lock is held while they call the
//! host, run a finalizer, read runtime class metadata or lock another object.
use crate::shared::SharedObject;
use crate::{Ctx, Result};

/// What an engine object answers for, beyond its typed state.
#[derive(Clone, Copy)]
pub struct Protocols {
    // prep-N5: a record retains its owner-selected schema through this table.
    pub record_schema: Option<&'static crate::record::RecordSchema>,
    /// Full owner-selected protocols and lifetime/scheduling facts.
    pub full: Option<&'static crate::payload::SharedFacts>,
    /// Diagnostic name of the table (also the adapters' view-registry key).
    pub name: &'static str,
    /// The C value kind (`BELA_VAL_SHARED` = 185 unless a legacy kind).
    pub c_kind: u32,
    /// Python's `repr` of the object.
    pub repr: Option<fn(&SharedObject, &Ctx<'_>) -> Result<String>>,
    /// Python's `len` of the object.
    pub len: Option<fn(&SharedObject, &Ctx<'_>) -> Result<usize>>,
    /// The expression the object projects to (contract A6.2): `Ok(None)`
    /// for one that projects to none. Only immutable state may project.
    pub to_expr: Option<fn(&SharedObject, &Ctx<'_>) -> Result<Option<bela_core::Expr>>>,
    /// `iter(obj)`: an iterator value (`Value::Iter`).
    pub iter: Option<fn(&SharedObject, &Ctx<'_>) -> Result<crate::Value>>,
    /// Native `getattr(obj, name)` (the host's attribute service for engine
    /// payloads): `Ok(None)` when the payload has no such attribute of its
    /// own, so the host's generic attribute handling continues.
    pub get_attr: Option<fn(&SharedObject, &Ctx<'_>, &str) -> Result<Option<crate::Value>>>,
    /// `obj.name(*args)` where the payload decides the callee (a member
    /// stored on it, a kind-specific owner): `Ok(None)` leaves the native
    /// default (`Kind.name`) to the caller.
    pub call_method: Option<
        fn(&SharedObject, &Ctx<'_>, &str, Vec<crate::Value>) -> Result<Option<crate::Value>>,
    >,
    /// A mapping's live `keys()`/`values()`/`items()` cursor.
    pub mapping_iter: Option<
        fn(&SharedObject, &Ctx<'_>, crate::container_protocol::Projection) -> Result<crate::Value>,
    >,
}

impl Protocols {
    /// A table answering nothing: every protocol falls back to legacy code.
    pub const EMPTY: Protocols = Protocols {
        record_schema: None,
        full: None,
        name: "",
        c_kind: SHARED_KIND,
        repr: None,
        len: None,
        to_expr: None,
        iter: None,
        get_attr: None,
        call_method: None,
        mapping_iter: None,
    };
}

/// `BELA_VAL_SHARED`.
pub const SHARED_KIND: u32 = 185;

/// A native context for protocol calls made without one (legacy `py_repr`).
pub fn native_ctx() -> Ctx<'static> {
    Ctx::new(bela_core::Context::global(), &crate::NativeHost)
}

#[cfg(test)]
#[path = "protocols/tests.rs"]
mod tests;
