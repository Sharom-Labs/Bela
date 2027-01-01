//! Expression nodes, the `Expr` handle, contexts and interning.
//!
//! Every node is hash-consed: a context's intern table holds one node per
//! distinct structure, so structurally identical expressions are the same
//! allocation, and equality and hashing are O(1). Nodes are reference counted
//! (`Arc`); the table holds weak references and a node removes itself from
//! the table when its last handle is dropped. See `docs/spikes/interning.md`.
//!
//! As in SymPy, a symbol's assumptions as given (`_assumptions_orig`) are
//! part of its identity but not of equality: `Symbol('c', complex=True)` and
//! `Symbol('c', complex=True, finite=True)` are different objects, which
//! `srepr` prints differently, but equal, with the same hash, and so are the
//! expressions built from them. Equal nodes form a class with one
//! representative, which equality compares (see `NodeInner::anchor`).

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

use crate::hash::{hash_bytes, mix};
use crate::number::Number;

const HAS_SUBS: u8 = 1;
const HAS_UNITS: u8 = 2;
/// A symbol that is an extended real number, not known to be finite.
const HAS_EXTENDED_SYMBOL: u8 = 4;

pub mod classes;
mod compound;
#[cfg(test)]
pub(crate) mod compound_golden_tests;
mod context;
pub(crate) mod dummy_numbers;
mod func;
mod special;
mod symbol;

pub use compound::*;
pub use context::*;
pub(crate) use context::{NodeInner, variants_alive};
pub(crate) use dummy_numbers::{auto_dummy_index, restart_dummy_numbers};
pub use func::*;
pub use special::*;
pub use symbol::*;

/// The contents of an expression node.
///
/// `Add` and `Mul` arguments are in canonical order, with any numeric
/// constant or coefficient first. Construct nodes through [`Context`] methods,
/// which canonicalize; a `Node` value itself is read-only.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Node {
    Number(Number),
    Symbol(Symbol),
    Special(Special),
    Add(Box<[Expr]>),
    Mul(Box<[Expr]>),
    /// `[base, exponent]`
    Pow([Expr; 2]),
    Func(Func, Box<[Expr]>),
    /// A user-defined function applied to arguments.
    Apply(crate::function::FunctionHead, Box<[Expr]>),
    /// A structural SymPy class (`Tuple`, `Derivative`, `Subs`).
    Compound(Compound, Box<[Expr]>),
    /// An instance of a user-defined `Basic` or `Expr` subclass.
    Opaque(crate::opaque::OpaqueClass, Box<[Expr]>),
    /// SymPy's `Str(name)`: an atom holding a string, used for the names
    /// of objects that are not symbols (a morphism, a category, ...).
    Str(Box<str>),
}

impl Node {
    /// Public child expressions, in order. Private storage slots of an
    /// extension class (Dimension's display symbol, DimensionSystem's
    /// mapper-instance token, Prefix's display/scale metadata, ...; see
    /// [`crate::ext::flags::PUBLIC_MASK`]) are not Basic arguments.
    pub fn args(&self) -> &[Expr] {
        match self {
            // An extension class's private storage slots (display metadata).
            Node::Compound(Compound::Ext(h), a) if let Some(n) = h.public_args() => &a[..n],
            // A poly's last child is its private domain token.
            Node::Compound(Compound::Poly | Compound::PurePoly, a) => &a[..a.len() - 1],
            Node::Opaque(c, a) if c.def().as_any().is::<crate::containers::NativeDict>() => {
                &a[..a.len() - 1]
            }
            Node::Add(a)
            | Node::Mul(a)
            | Node::Func(_, a)
            | Node::Apply(_, a)
            | Node::Compound(_, a)
            | Node::Opaque(_, a) => a,
            Node::Pow(a) => a,
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) | Node::Str(_) => &[],
        }
    }

    fn tag(&self) -> u8 {
        match self {
            Node::Number(_) => 0,
            Node::Special(_) => 1,
            Node::Symbol(_) => 2,
            Node::Pow(_) => 3,
            Node::Func(..) => 4,
            Node::Apply(..) => 7,
            Node::Compound(..) => 8,
            Node::Opaque(..) => 9,
            Node::Str(_) => 10,
            Node::Mul(_) => 5,
            Node::Add(_) => 6,
        }
    }

    fn structural_hash(&self) -> u64 {
        let children = |tag: u64, args: &[Expr]| args.iter().fold(tag, |h, a| mix(h, a.0.hash));
        match self {
            Node::Number(n) => n.hash64(),
            Node::Symbol(s) => {
                if s.identity_by_key {
                    return mix(0x28, s.subclass_key().expect("identity key").0.hash);
                }
                let h = s
                    .assumptions
                    .iter()
                    .fold(hash_bytes(0x21, s.name.as_bytes()), |h, (f, v)| {
                        mix(h, (*f as u64) << 1 | *v as u64)
                    });
                s.kind.hash(h)
            }
            Node::Special(s) => mix(0x22, *s as u64),
            Node::Add(a) => children(0x31, a),
            Node::Mul(a) => children(0x32, a),
            Node::Pow(a) => children(0x33, a),
            Node::Func(f, a) => children(mix(0x34, *f as u64), a),
            Node::Apply(h, a) => children(mix(0x35, h.application_hash()), a),
            Node::Compound(k @ Compound::Ext(h), a) if let Some(n) = h.public_args() => {
                children(mix(0x36, k.code()), &a[..n])
            }
            Node::Compound(k, a) => children(mix(0x36, k.without_claim().code()), a),
            // By name, so that hashes are reproducible; classes with the
            // same name are told apart by equality.
            Node::Opaque(c, a) => children(hash_bytes(0x37, c.name().as_bytes()), a),
            Node::Str(s) => hash_bytes(0x23, s.as_bytes()),
        }
    }

    /// All stored children, including slots hidden from public `args`.
    pub(crate) fn storage_args(&self) -> &[Expr] {
        match self {
            Node::Add(a)
            | Node::Mul(a)
            | Node::Func(_, a)
            | Node::Apply(_, a)
            | Node::Compound(_, a)
            | Node::Opaque(_, a) => a,
            Node::Pow(a) => a,
            Node::Symbol(s) => s.declaration_args(),
            Node::Number(_) | Node::Special(_) | Node::Str(_) => &[],
        }
    }

    fn take_children(&mut self) -> Vec<Expr> {
        match std::mem::replace(self, Node::Special(Special::NaN)) {
            Node::Add(a)
            | Node::Mul(a)
            | Node::Func(_, a)
            | Node::Apply(_, a)
            | Node::Compound(_, a)
            | Node::Opaque(_, a) => a.into_vec(),
            Node::Pow(a) => a.into(),
            Node::Symbol(s) => s.into_children(),
            Node::Number(_) | Node::Special(_) | Node::Str(_) => Vec::new(),
        }
    }
}

/// A handle to an immutable, interned expression. Cloning is cheap.
///
/// Equality and hashing are structural, in O(1) time: structurally equal
/// expressions in a context are the same node, or (when their symbols differ
/// in the assumptions as given) nodes with the same class representative.
/// `Ord` is the canonical argument order.
#[derive(Clone)]
pub struct Expr(pub(crate) Arc<NodeInner>);

impl Expr {
    pub fn boolean_argset(&self) -> Option<Vec<Expr>> {
        let order = self
            .0
            .bool_argset
            .as_ref()?
            .lock()
            .expect("boolean argset poisoned");
        if order.is_empty() {
            return None;
        }
        Some(
            order
                .iter()
                .map(|i| self.args()[*i as usize].clone())
                .collect(),
        )
    }

    pub(crate) fn set_boolean_argset(&self, args: &[Expr]) {
        if let Some(slot) = &self.0.bool_argset {
            *slot.lock().expect("boolean argset poisoned") = args
                .iter()
                .map(|a| {
                    self.args()
                        .iter()
                        .position(|b| a == b)
                        .expect("argument present") as u32
                })
                .collect();
        }
    }

    pub fn node(&self) -> &Node {
        &self.0.node
    }

    pub fn args(&self) -> &[Expr] {
        self.0.node.args()
    }

    pub fn context(&self) -> Context {
        Context(self.0.ctx.clone())
    }

    /// Whether `self` contains no symbols (SymPy's `is_number`).
    pub fn is_constant(&self) -> bool {
        !self.0.has_symbols
    }

    /// Whether the expression contains an `AccumulationBounds` (computed
    /// at construction).
    pub fn has_accum(&self) -> bool {
        self.0.has_accum
    }

    /// Whether the expression contains `I` (computed at construction).
    pub fn has_imaginary_unit(&self) -> bool {
        self.0.has_i
    }

    /// Whether no assumption query can find the expression infinite:
    /// when true, `facts(self).finite()` is never `Some(false)`. Computed at
    /// construction from the arguments; false when unsure.
    pub fn never_infinite(&self) -> bool {
        self.0.never_infinite
    }

    /// Whether the expression contains a symbol that is an extended real
    /// number and not known to be finite (computed at construction).
    pub(crate) fn has_extended_symbol(&self) -> bool {
        self.0.descendant_flags & HAS_EXTENDED_SYMBOL != 0
    }

    /// Whether all arguments are numbers, for the classes for which
    /// `is_number` asks that (computed at construction).
    pub(crate) fn numeric_arguments(&self) -> bool {
        self.0.numeric_arguments
    }

    /// Whether the expression contains a `log` (computed at construction).
    pub fn has_log(&self) -> bool {
        self.0.has_log
    }

    /// Whether the expression contains a `CRootOf` or `RootSum` (whose
    /// equality is by `PurePoly`), computed at construction.
    pub fn has_pure(&self) -> bool {
        self.0.has_pure
    }

    /// The position of the node's class in `Basic.compare`'s list of
    /// classes, filled on first use by `order` (`u8::MAX` until then).
    pub(crate) fn class_rank_cell(&self) -> &std::sync::atomic::AtomicU8 {
        &self.0.class_rank
    }

    /// The commutativity of a sum, product, or power, filled on first use by
    /// `assume` (`u8::MAX` until then).
    pub(crate) fn commutative_slot_cell(&self) -> &std::sync::atomic::AtomicU8 {
        &self.0.commutative_slot
    }

    /// Whether the expression contains a `Subs` (computed at construction):
    /// the only class whose `Basic.compare` can raise.
    pub fn has_subs(&self) -> bool {
        self.0.descendant_flags & HAS_SUBS != 0
    }

    /// Whether a native unit occurs in this expression.
    pub fn has_units(&self) -> bool {
        self.0.descendant_flags & HAS_UNITS != 0
    }

    /// Whether the expression contains an instance of a user-defined class
    /// (a [`Node::Opaque`]), computed at construction.
    pub fn has_opaque(&self) -> bool {
        self.0.has_opaque
    }

    /// Whether the expression contains an instance of a user class whose
    /// hooks may answer differently from call to call (one not marked
    /// [pure](crate::opaque::OpaqueClass::is_pure)), computed at
    /// construction: what keeps it out of the memos.
    pub fn has_impure_opaque(&self) -> bool {
        self.0.has_impure
    }

    /// Whether evaluating the expression may call the host: it contains
    /// host-backed class instances, function applications or symbols.
    /// Purity alone does not remove host affinity: pure Python hooks still
    /// require the caller's lock. A parallel region keeps such expressions
    /// on the calling thread.
    #[inline]
    pub fn needs_host(&self) -> bool {
        self.0.needs_host
    }

    /// Whether the expression may be noncommutative: it contains an
    /// instance of a user class, a noncommutative symbol or an application
    /// of a noncommutative function. When false, the expression commutes
    /// (the fast path); when true, ask `assume::commutes`.
    #[inline]
    pub fn maybe_nc(&self) -> bool {
        self.0.maybe_nc
    }

    /// Whether this is an unevaluated sum or product whose arguments are in
    /// the order given rather than SymPy's canonical order.
    pub fn is_ordered(&self) -> bool {
        self.0.ordered
    }

    pub(crate) fn assoc_evaluated(&self) -> bool {
        self.0.assoc_state == AssocState::Evaluated
    }

    pub(crate) fn assoc_state(&self) -> AssocState {
        self.0.assoc_state
    }

    /// The explicit associative instance slot, including a frozen unknown.
    /// None means the layout has no explicit slot and uses its default rules.
    pub fn assoc_commutative(&self) -> Option<Option<bool>> {
        match self.0.assoc_state {
            AssocState::Commutative(value) => Some(value),
            _ => None,
        }
    }

    /// The cached SymPy argument order, computing it with `f` on first use.
    pub(crate) fn sympy_order(
        &self,
        f: impl FnOnce() -> Box<[u32]>,
    ) -> std::borrow::Cow<'_, [u32]> {
        if let Some(order) = self.0.sympy_order.get() {
            return std::borrow::Cow::Borrowed(order);
        }
        let stamp = crate::build::func::eval_stamp();
        let order = f();
        if stamp.is_none() || crate::build::func::eval_stamp() != stamp {
            return std::borrow::Cow::Owned(order.into_vec());
        }
        std::borrow::Cow::Borrowed(self.0.sympy_order.get_or_init(|| order))
    }

    /// The cached `sort_key()`, computing it with `f` on first use. Never
    /// store an interrupted computation, including failed numeric evalf.
    pub(crate) fn sort_key_cached(
        &self,
        f: impl FnOnce() -> crate::order::Key,
    ) -> crate::order::Key {
        if let Some(k) = self.0.sort_key.get() {
            return k.clone();
        }
        let stamp = crate::build::func::eval_stamp();
        let k = f();
        if stamp.is_none() || crate::build::func::eval_stamp() != stamp {
            return k;
        }
        self.0.sort_key.get_or_init(|| k).clone()
    }

    /// A pointer slot for a host binding, null until the host sets it. The
    /// Python bindings keep the node's live Python object here, so the same
    /// node always comes back as the same object while that object is
    /// alive. The core never reads or writes it.
    #[inline]
    pub fn host_slot(&self) -> &std::sync::atomic::AtomicPtr<()> {
        &self.0.host
    }

    /// Storage for this node's cached assumption facts.
    pub(crate) fn fact_cell(&self) -> &std::sync::atomic::AtomicU64 {
        &self.0.facts
    }

    /// The structural hash, identical across runs and platforms.
    pub fn structural_hash(&self) -> u64 {
        self.0.hash
    }

    pub fn as_number(&self) -> Option<&Number> {
        match &self.0.node {
            Node::Number(n) => Some(n),
            _ => None,
        }
    }

    pub fn is_number(&self) -> bool {
        self.as_number().is_some()
    }

    pub fn is_zero(&self) -> bool {
        self.as_number()
            .is_some_and(|n| n.is_zero() && n.is_exact())
    }

    pub fn is_one(&self) -> bool {
        self.as_number().is_some_and(Number::is_one)
    }

    /// Whether both handles are the same node (identity, not equality).
    #[inline]
    pub(crate) fn ptr_eq(&self, other: &Expr) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Whether both handles refer to the same context.
    pub fn same_context(&self, other: &Expr) -> bool {
        Arc::ptr_eq(&self.0.ctx, &other.0.ctx)
    }

    /// Release this handle as a raw pointer, for FFI. Reclaim it with
    /// [`Expr::from_raw`].
    #[doc(hidden)]
    pub fn into_raw(self) -> *const std::ffi::c_void {
        Arc::into_raw(self.0).cast()
    }

    /// # Safety
    /// `p` must come from [`Expr::into_raw`] and not have been reclaimed.
    #[doc(hidden)]
    pub unsafe fn from_raw(p: *const std::ffi::c_void) -> Expr {
        Expr(unsafe { Arc::from_raw(p.cast()) })
    }

    /// Borrow a raw pointer as a handle without taking ownership.
    ///
    /// # Safety
    /// `p` must come from [`Expr::into_raw`] and still be live.
    #[doc(hidden)]
    pub unsafe fn clone_from_raw(p: *const std::ffi::c_void) -> Expr {
        let p = p.cast::<NodeInner>();
        unsafe {
            Arc::increment_strong_count(p);
            Expr(Arc::from_raw(p))
        }
    }

    /// The node's address as a borrowed raw pointer, valid while `self` is.
    #[doc(hidden)]
    pub fn as_raw(&self) -> *const std::ffi::c_void {
        Arc::as_ptr(&self.0).cast()
    }

    /// Stable address of the node, usable as an identity key.
    pub fn id(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }

    /// The number of handles keeping the node alive (this one included).
    /// A host binding uses it to tell whether the node is held only by
    /// handles it knows of (see the Python bindings' `node_state`).
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.0)
    }

    /// The representative of the node's equality class when that is
    /// another node, which this one keeps alive (see `NodeInner::anchor`).
    pub fn class_anchor(&self) -> Option<&Expr> {
        self.0.anchor.as_ref()
    }

    /// A weak handle, which doesn't keep the node alive (but keeps its
    /// address from being reused, so `id` stays a valid key).
    pub fn downgrade(&self) -> WeakExpr {
        WeakExpr(Arc::downgrade(&self.0))
    }
}

/// A weak handle on an expression; see [`Expr::downgrade`].
#[derive(Clone)]
pub struct WeakExpr(Weak<NodeInner>);

impl WeakExpr {
    /// The expression, if it is still alive.
    pub fn upgrade(&self) -> Option<Expr> {
        self.0.upgrade().map(Expr)
    }

    /// Whether the expression is still alive.
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() > 0
    }
}

impl PartialEq for Expr {
    #[inline]
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0) || (context::variants_alive() && self.0.anchor() == o.0.anchor())
    }
}

impl Eq for Expr {}

impl Hash for Expr {
    #[inline]
    fn hash<H: Hasher>(&self, h: &mut H) {
        h.write_u64(self.0.hash)
    }
}

impl Ord for Expr {
    /// Canonical order: numbers first, then by structural hash, with a full
    /// structural comparison to break (rare) hash ties.
    fn cmp(&self, o: &Self) -> Ordering {
        if self == o {
            return Ordering::Equal;
        }
        // Coefficients (numbers, oo, -oo, nan and zoo) sort first.
        let rank = |e: &Expr| {
            !(e.is_number()
                || matches!(
                    e.node(),
                    Node::Special(
                        Special::Infinity
                            | Special::NegativeInfinity
                            | Special::NaN
                            | Special::ComplexInfinity
                    )
                ))
        };
        rank(self)
            .cmp(&rank(o))
            .then(self.0.hash.cmp(&o.0.hash))
            .then_with(|| crate::recursion::with_stack(|| structural_cmp(self, o)))
    }
}

impl PartialOrd for Expr {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

fn structural_cmp(a: &Expr, b: &Expr) -> Ordering {
    let (na, nb) = (a.node(), b.node());
    na.tag().cmp(&nb.tag()).then_with(|| match (na, nb) {
        (Node::Number(x), Node::Number(y)) => x.structural_cmp(y),
        (Node::Symbol(x), Node::Symbol(y)) => x
            .name
            .cmp(&y.name)
            .then_with(|| x.assumptions.cmp(&y.assumptions))
            .then_with(|| x.kind.cmp(&y.kind)),
        (Node::Special(x), Node::Special(y)) => (*x as u8).cmp(&(*y as u8)),
        (Node::Func(f, xs), Node::Func(g, ys)) => f.cmp(g).then_with(|| xs.cmp(ys)),
        (Node::Apply(f, xs), Node::Apply(g, ys)) => f.id().cmp(&g.id()).then_with(|| xs.cmp(ys)),
        (Node::Compound(f, xs), Node::Compound(g, ys)) => f.cmp(g).then_with(|| xs.cmp(ys)),
        (Node::Opaque(f, xs), Node::Opaque(g, ys)) => f.id().cmp(&g.id()).then_with(|| xs.cmp(ys)),
        _ => na.args().cmp(nb.args()),
    })
}

#[cfg(test)]
mod tests;
