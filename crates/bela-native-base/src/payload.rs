//! Owner-selected immutable values. Tokens pair a protocol descriptor with its
//! concrete storage; runtime never selects an owner by a TypeId or class name.
#[cfg(test)]
mod tests;
use std::any::Any;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::object::class::ClassSpec;
use crate::shared::SharedObject;
use crate::{Ctx, Result, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attempt<T> {
    Declined,
    Handled(T),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Render {
    Str,
    Repr,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyMode {
    Shallow,
    Deep,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exposure {
    Public,
    SnapshotOnly,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    TrueDiv,
    FloorDiv,
    Mod,
    Pow,
    And,
    Or,
    Xor,
    LShift,
    RShift,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
    Invert,
    Abs,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperandSide {
    Left,
    Right,
}

/// The same memo is passed through every owner participating in one copy.
#[derive(Default)]
pub struct CopyMemo {
    values: HashMap<(usize, usize), Value>,
    pub(crate) runtime: HashMap<usize, Value>,
}
impl CopyMemo {
    pub fn get(&self, original: &Value) -> Option<Value> {
        if let Value::Shared(object) = original {
            return self.runtime.get(&object.identity()).cloned();
        }
        self.values.get(&identity(original)?).cloned()
    }
    pub fn remember(&mut self, original: &Value, copy: Value) {
        if let Value::Shared(object) = original {
            self.runtime.insert(object.identity(), copy);
            return;
        }
        if let Some(key) = identity(original) {
            self.values.insert(key, copy);
        }
    }
}
fn identity(value: &Value) -> Option<(usize, usize)> {
    match value {
        Value::Shared(object) => Some((object.identity(), 0)),
        Value::Payload(payload) => Some((
            Arc::as_ptr(&payload.data) as *const () as usize,
            payload.descriptor as *const PayloadDescriptor as usize,
        )),
        _ => None,
    }
}

/// Owner-selected protocol membership, distinct from availability of an
/// individual slot (Python's iterable/sequence exclusions are independent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueFlags(u8);
impl ValueFlags {
    pub const EMPTY: Self = Self(0);
    /// A retained expression carrier distinct from an ordinary core Expr.
    pub const RETAINED_EXPRESSION: Self = Self(32);
    pub const NATIVE_RESULT: Self = Self(1);
    pub const ITERABLE: Self = Self(2);
    pub const SEQUENCE: Self = Self(4);
    pub const SUPPORTS_ITERATION: Self = Self(8);
    /// An extracted pre-existing context-free expression rendering policy.
    pub const LEGACY_RENDER: Self = Self(16);
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

pub struct ValueProtocols<R: ?Sized + 'static = Payload> {
    pub mro: Option<fn(&R) -> Vec<&'static str>>,
    pub flags: ValueFlags,
    pub type_name: fn(&R) -> &'static str,
    pub class: fn(&R) -> Option<&'static ClassSpec>,
    pub identity: fn(&R) -> Option<usize>,
    pub c_kind: fn(&R) -> u32,
    pub render: fn(&R, &Ctx<'_>, Render) -> Result<String>,
    pub to_expr: fn(&R, &Ctx<'_>) -> Result<Option<bela_core::Expr>>,
    pub truth: Option<fn(&R, &Ctx<'_>) -> Result<bool>>,
    pub hash: Option<fn(&R, &Ctx<'_>) -> Result<i64>>,
    pub compare: Option<fn(&R, &Ctx<'_>, &Value, CompareOp) -> Result<Attempt<Value>>>,
    pub binary: Option<fn(&R, &Ctx<'_>, &Value, BinaryOp, OperandSide) -> Result<Attempt<Value>>>,
    pub unary: Option<fn(&R, &Ctx<'_>, UnaryOp) -> Result<Attempt<Value>>>,
    pub len: Option<fn(&R, &Ctx<'_>) -> Result<usize>>,
    pub item: Option<fn(&R, &Ctx<'_>, &Value) -> Result<Value>>,
    pub iter: Option<fn(&R, &Ctx<'_>) -> Result<Value>>,
    pub get_attr: Option<fn(&R, &Ctx<'_>, &str) -> Result<Attempt<Value>>>,
    pub call_method:
        Option<fn(&R, &Ctx<'_>, &str, Vec<Value>, Vec<(String, Value)>) -> Result<Attempt<Value>>>,
    pub copy: fn(&R, &Ctx<'_>, CopyMode, &mut CopyMemo) -> Result<Value>,
}

/// Mechanical ownership/layout conversion selected by the requesting owner.
pub struct CapabilitySpec {
    pub key: &'static str,
    pub native: fn(&Ctx<'_>, &Value, &[Value]) -> Result<Attempt<Value>>,
}
pub struct CapabilityRequest<'a> {
    pub spec: &'static CapabilitySpec,
    pub arguments: &'a [Value],
}

pub struct PayloadSpec {
    // prep-N4: compatibility for pre-object-model owner values.
    pub legacy_mro: Option<fn(&Payload) -> Vec<&'static str>>,
    pub fallible_conversion: bool,
    pub key: &'static str,
    pub exposure: Exposure,
    pub protocols: &'static ValueProtocols,
    /// The pre-existing context-free Value API. Owners use retained context
    /// data when needed; runtime does not manufacture a global Context.
    pub legacy_render: fn(&Payload, Render) -> Result<String>,
    pub debug: fn(&Payload, &mut std::fmt::Formatter<'_>) -> std::fmt::Result,
    pub legacy_expr: fn(&Payload) -> Option<bela_core::Expr>,
    pub legacy_truth: Option<fn(&Payload) -> Result<bool>>,
    pub context: fn(&Payload, &bela_core::Context) -> Result<()>,
    pub runtime_free: fn(&Payload) -> bool,
    pub trace_unique: fn(&Payload, &mut dyn FnMut(&Value) -> bool) -> bool,
    pub clear_unique: Option<fn(&Payload)>,
    // prep-N7: cold owner metadata only; the Value carrier is unchanged.
    /// Optional mechanical primitive access, selected once per stream borrow.
    pub stream: Option<&'static crate::stream::Protocol>,
    /// Legacy optional builtin name; None keeps host-owned type inspection.
    pub legacy_type_name: fn(&Payload) -> Option<&'static str>,
}
pub struct PayloadDescriptor {
    spec: PayloadSpec,
    storage_type: fn() -> std::any::TypeId,
}
impl PayloadDescriptor {
    /// A caller first selects the owning descriptor. TypeId only validates its
    /// declared transport schema; it never chooses the owning family.
    pub fn from_arc<T: Send + Sync + 'static>(&'static self, data: Arc<T>) -> Option<Value> {
        if (self.storage_type)() != std::any::TypeId::of::<T>() {
            return None;
        }
        let raw: *const (dyn Any + Send + Sync) = Arc::into_raw(data);
        // SAFETY: preserve the original allocation and its one owning reference;
        // unsizing changes only pointer metadata. Selected borrowed Arc views
        // can subsequently reconstruct a non-dropping, lifetime-bound handle.
        let data = unsafe { Arc::from_raw(raw) };
        Some(Value::Payload(Payload {
            descriptor: self,
            data,
        }))
    }
    pub fn into_arc<T: Send + Sync + 'static>(&'static self, value: Value) -> Option<Arc<T>> {
        let Value::Payload(payload) = value else {
            return None;
        };
        if !std::ptr::eq(payload.descriptor, self) {
            return None;
        }
        payload.data.downcast().ok()
    }

    pub fn spec(&self) -> &PayloadSpec {
        &self.spec
    }
}
#[derive(Clone)]
pub struct Payload {
    descriptor: &'static PayloadDescriptor,
    data: Arc<dyn Any + Send + Sync>,
}
impl Payload {
    pub fn descriptor(&self) -> &'static PayloadDescriptor {
        self.descriptor
    }
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.data)
    }
}
impl std::fmt::Debug for Payload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Payload")
            .field(&self.descriptor.spec.key)
            .finish()
    }
}
pub struct PayloadType<T: Send + Sync + 'static> {
    descriptor: PayloadDescriptor,
    marker: PhantomData<fn() -> T>,
}
impl<T: Send + Sync + 'static> PayloadType<T> {
    pub const fn new(spec: PayloadSpec) -> Self {
        Self {
            descriptor: PayloadDescriptor {
                spec,
                storage_type: std::any::TypeId::of::<T>,
            },
            marker: PhantomData,
        }
    }
    pub const fn descriptor(&'static self) -> &'static PayloadDescriptor {
        &self.descriptor
    }
    pub fn value(&'static self, data: Arc<T>) -> Value {
        Value::Payload(Payload {
            descriptor: self.descriptor(),
            data,
        })
    }
    pub fn get<'a>(&'static self, value: &'a Value) -> Option<&'a T> {
        if let Value::Payload(payload) = value {
            self.borrow(payload)
        } else {
            None
        }
    }
    /// Select only this explicit owning schema.
    #[inline]
    pub fn matches(&'static self, payload: &Payload) -> bool {
        std::ptr::eq(payload.descriptor, self.descriptor())
    }
    pub fn borrow<'a>(&'static self, payload: &'a Payload) -> Option<&'a T> {
        if !std::ptr::eq(payload.descriptor, self.descriptor()) {
            return None;
        }
        payload.data.downcast_ref()
    }
    /// Transfer an owned transport without incrementing its storage Arc. This
    /// is the consuming counterpart of retain, not another object allocation.
    pub fn into_arc(&'static self, value: Value) -> Option<Arc<T>> {
        let Value::Payload(payload) = value else {
            return None;
        };
        if !std::ptr::eq(payload.descriptor, self.descriptor()) {
            return None;
        }
        payload.data.downcast().ok()
    }
    pub fn retain(&'static self, value: &Value) -> Option<Arc<T>> {
        let Value::Payload(payload) = value else {
            return None;
        };
        self.retain_payload(payload)
    }
    /// Retain directly from an owner protocol without cloning a temporary Value.
    // prep-N4
    pub fn retain_payload(&'static self, payload: &Payload) -> Option<Arc<T>> {
        if !std::ptr::eq(payload.descriptor, self.descriptor()) {
            return None;
        }
        Arc::clone(&payload.data).downcast().ok()
    }
}

/// A lifetime-bound view of an existing erased Arc handle. It never owns an
/// additional strong reference; cloning the handle explicitly does.
pub struct BorrowedArc<'a, T: Send + Sync + 'static> {
    handle: std::mem::ManuallyDrop<Arc<T>>,
    owner: PhantomData<&'a Payload>,
}
impl<T: Send + Sync + 'static> std::ops::Deref for BorrowedArc<'_, T> {
    type Target = Arc<T>;
    fn deref(&self) -> &Arc<T> {
        &self.handle
    }
}
/// Transport an existing Arc directly, without allocating an Arc<Arc<T>>.
/// The selected owner's borrowed pattern still sees its original Arc handle.
pub struct ArcPayloadType<T: Send + Sync + 'static>(PayloadType<T>);
impl<T: Send + Sync + 'static> ArcPayloadType<T> {
    pub const fn new(spec: PayloadSpec) -> Self {
        Self(PayloadType::new(spec))
    }
    pub const fn descriptor(&'static self) -> &'static PayloadDescriptor {
        self.0.descriptor()
    }
    #[inline]
    pub fn value(&'static self, data: Arc<T>) -> Value {
        // Establish the raw-Arc provenance required by from_raw in borrowed
        // handle views, while transferring the existing strong reference.
        let raw: *const (dyn Any + Send + Sync) = Arc::into_raw(data);
        // SAFETY: raw came from Arc<T>::into_raw; unsizing retains T's data
        // address, size, alignment and allocator. This is its owning handle.
        let data = unsafe { Arc::from_raw(raw) };
        Value::Payload(Payload {
            descriptor: self.0.descriptor(),
            data,
        })
    }
    #[inline]
    pub fn data<'a>(&'static self, value: &'a Value) -> Option<&'a T> {
        self.0.get(value)
    }
    pub fn borrow_data<'a>(&'static self, payload: &'a Payload) -> Option<&'a T> {
        self.0.borrow(payload)
    }
    #[inline]
    pub fn get<'a>(&'static self, value: &'a Value) -> Option<BorrowedArc<'a, T>> {
        match value {
            Value::Payload(p) => self.borrow(p),
            _ => None,
        }
    }
    #[inline]
    pub fn matches(&'static self, payload: &Payload) -> bool {
        self.0.matches(payload)
    }
    #[inline]
    pub fn borrow<'a>(&'static self, payload: &'a Payload) -> Option<BorrowedArc<'a, T>> {
        self.0.borrow(payload)?;
        // SAFETY: the private selected descriptor proves this is the original
        // Arc<T> allocation, whose raw provenance was established by value().
        // from_raw reconstructs its handle without retaining
        // it; ManuallyDrop prevents releasing the borrowed reference. The
        // lifetime ties every view to the actual owning Payload.
        let handle = unsafe { Arc::from_raw(Arc::as_ptr(&payload.data).cast::<T>()) };
        Some(BorrowedArc {
            handle: std::mem::ManuallyDrop::new(handle),
            owner: PhantomData,
        })
    }
}

impl<T: Send + Sync + 'static> ArcPayloadType<T> {
    pub fn into_arc(&'static self, value: Value) -> Option<Arc<T>> {
        self.0.into_arc(value)
    }
}

/// Read immutable owner metadata without projecting or inspecting its data.
pub fn flags(value: &Value) -> ValueFlags {
    match value {
        Value::Payload(p) => p.descriptor().spec().protocols.flags,
        Value::Shared(o) => o
            .owner_facts()
            .map_or(ValueFlags::EMPTY, |s| s.protocols.flags),
        _ => ValueFlags::EMPTY,
    }
}
pub fn nominal_mro(value: &Value) -> Option<Vec<&'static str>> {
    match value {
        Value::Payload(p) => p.descriptor().spec().protocols.mro.map(|f| f(p)),
        Value::Shared(o) => o.owner_facts().and_then(|s| s.protocols.mro.map(|f| f(o))),
        _ => None,
    }
}

// Only descriptor-selected owners enter these callbacks. No type-name probe,
// projection, downcast, lock or registry scan occurs on the neutral boundary.
macro_rules! owner_slot {
    ($c:expr, $value:expr, $slot:ident $(, $arg:expr)*) => {{
        match $value {
            Value::Payload(p) => {
                let s = p.descriptor().spec();
                s.protocols.$slot.map(|f| (s.context)(p, $c.core).and_then(|()| f(p, $c $(, $arg)*)))
            }
            Value::Shared(object) => object.owner_facts().and_then(|s|
                s.protocols.$slot.map(|f| (s.context)(object, $c.core).and_then(|()| f(object, $c $(, $arg)*)))),
            Value::Expr(expression) => crate::registry::expression_routes(expression).iter()
                .find_map(|route| route.protocols.$slot)
                .map(|f| f(expression, $c $(, $arg)*)),
            _ => None,
        }
    }};
}
pub fn truth(c: &Ctx<'_>, value: &Value) -> Option<Result<bool>> {
    owner_slot!(c, value, truth)
}
pub fn len(c: &Ctx<'_>, value: &Value) -> Option<Result<usize>> {
    owner_slot!(c, value, len)
}
pub fn item(c: &Ctx<'_>, value: &Value, key: &Value) -> Option<Result<Value>> {
    // Expression subscription must first honor the class's __getitem__, which
    // handles retained host keys. indexed::item dispatches expression routes
    // afterward, as it did before expression slots joined owner_slot!.
    if matches!(value, Value::Expr(_)) {
        return None;
    }
    owner_slot!(c, value, item, key)
}
pub fn iter(c: &Ctx<'_>, value: &Value) -> Option<Result<Value>> {
    owner_slot!(c, value, iter)
}
pub fn get_attr(c: &Ctx<'_>, value: &Value, name: &str) -> Option<Result<Attempt<Value>>> {
    owner_slot!(c, value, get_attr, name)
}
pub fn call_method(
    c: &Ctx<'_>,
    value: &Value,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Option<Result<Attempt<Value>>> {
    owner_slot!(c, value, call_method, name, args, kwargs)
}
pub fn unary(c: &Ctx<'_>, value: &Value, op: UnaryOp) -> Option<Result<Attempt<Value>>> {
    owner_slot!(c, value, unary, op)
}
pub fn compare(
    c: &Ctx<'_>,
    value: &Value,
    other: &Value,
    op: CompareOp,
) -> Option<Result<Attempt<Value>>> {
    owner_slot!(c, value, compare, other, op)
}
pub fn binary(
    c: &Ctx<'_>,
    value: &Value,
    other: &Value,
    op: BinaryOp,
    side: OperandSide,
) -> Option<Result<Attempt<Value>>> {
    owner_slot!(c, value, binary, other, op, side)
}
pub fn hash(c: &Ctx<'_>, value: &Value) -> Option<Result<i64>> {
    owner_slot!(c, value, hash)
}

/// Copy through the same owner table and memo. A graph owner remembers its
/// placeholder before recursively copying children; runtime never snapshots its
/// mutable fields or holds the owner's lock across a callback.
pub fn copy(c: &Ctx<'_>, value: &Value, mode: CopyMode, memo: &mut CopyMemo) -> Result<Value> {
    if let Some(copied) = memo.get(value) {
        return Ok(copied);
    }
    let copied = match value {
        Value::Payload(payload) => {
            let spec = payload.descriptor().spec();
            (spec.context)(payload, c.core)?;
            (spec.protocols.copy)(payload, c, mode, memo)?
        }
        Value::Shared(object) if object.owner_facts().is_some() => {
            let spec = object.owner_facts().expect("checked");
            (spec.context)(object, c.core)?;
            (spec.protocols.copy)(object, c, mode, memo)?
        }
        _ => return crate::object::copy::with_owner_memo(c, value, mode, memo),
    };
    memo.remember(value, copied.clone());
    Ok(copied)
}

/// Public adapters reject internal transports even when nested in a snapshot
/// container. No projection, allocation or inspection of opaque owner data.
pub fn snapshot_only(value: &Value) -> Option<&'static PayloadDescriptor> {
    match value {
        Value::Payload(payload)
            if payload.descriptor().spec().exposure == Exposure::SnapshotOnly =>
        {
            Some(payload.descriptor())
        }
        Value::List(values)
        | Value::Tuple(values)
        | Value::Set(values)
        | Value::FrozenSet(values) => values.iter().find_map(snapshot_only),
        Value::Dict(pairs) => pairs
            .iter()
            .find_map(|(key, value)| snapshot_only(key).or_else(|| snapshot_only(value))),
        _ => None,
    }
}

/// Additional facts for mutable owners. The existing Shared allocation,
/// locks and weak views remain the authority; no Payload wrapper is involved.
pub struct SharedFacts {
    pub protocols: &'static ValueProtocols<SharedObject>,
    pub context: fn(&SharedObject, &bela_core::Context) -> Result<()>,
    pub runtime_free: fn(&SharedObject) -> bool,
    pub trace_unique: fn(&SharedObject, &mut dyn FnMut(&Value) -> bool) -> bool,
    pub clear_unique: Option<fn(&SharedObject)>,
}

// prep-N4: generic capability transport for compatibility consumers.
pub fn request(
    c: &Ctx<'_>,
    key: &str,
    source: &Value,
    arguments: &[Value],
) -> Result<Attempt<Value>> {
    let spec = crate::registry::capability(key)
        .ok_or_else(|| bela_core::Error::Runtime(format!("missing native capability {key}")))?;
    c.host
        .capability(c.core, source, CapabilityRequest { spec, arguments })
}
/// Opted-in owner rendering of a pre-existing context-free expression view.
pub fn legacy_expression_render(
    expression: &bela_core::Expr,
    mode: Render,
) -> Option<Result<String>> {
    crate::registry::expression_routes(expression)
        .iter()
        .find(|route| route.protocols.flags.contains(ValueFlags::LEGACY_RENDER))
        .map(|route| (route.protocols.render)(expression, &crate::protocols::native_ctx(), mode))
}
