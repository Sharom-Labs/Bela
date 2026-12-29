//! User-defined subclasses of SymPy's `Basic` and `Expr`: opaque nodes.
//!
//! SymPy code often subclasses `Basic` or `Expr` directly (not `Function`),
//! with `__new__`, `_eval_*` hooks and printer methods of its own. bela
//! represents an instance as a [`Node::Opaque`](crate::Node::Opaque) node:
//! an [`OpaqueClass`] plus the arguments. Its identity is (class, args), as
//! with SymPy's default `_hashable_content`.
//!
//! The class is opaque to the core: everything it knows about it is in the
//! [`ClassSpec`] given when the class was registered (its name, `class_key`,
//! default assumptions, which hooks it defines), and the hooks themselves
//! are called through the [`OpaqueDef`] trait object, which the Python
//! bindings implement by calling back into the class.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::assume::Fact;
use crate::expr::{Context, Expr};

pub fn assoc_is_mul(e: &Expr) -> Option<bool> {
    match e.node() {
        crate::Node::Add(_) => Some(false),
        crate::Node::Mul(_) => Some(true),
        crate::Node::Opaque(class, _) => class.def().assoc_is_mul(),
        _ => None,
    }
}

/// Native argument-layout view for inherited operator methods/printers.
/// This does not replace the host-owned expression or its class identity.
pub fn native_assoc(e: &Expr) -> Option<Expr> {
    let crate::Node::Opaque(class, args) = e.node() else {
        return None;
    };
    let mul = class.def().assoc_is_mul()?;
    let context = e.context();
    let native = context.ordered_assoc(
        args.to_vec(),
        if mul {
            crate::Node::Mul
        } else {
            crate::Node::Add
        },
        i64::from(mul),
    );
    Some(context.with_assoc_state(native, e.assoc_state()))
}

/// A Python rich comparison operator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RichCmp {
    Lt,
    Le,
    Gt,
    Ge,
}

/// Python's `x <op> y` when `x` or `y` is an instance of a class with rich
/// comparisons of its own ([`hooks::RICHCMP`]); `None` when neither is, so
/// bela's own comparison applies. See [`OpaqueDef::rich_compare`].
pub(crate) fn rich_compare(x: &Expr, y: &Expr, op: RichCmp) -> Option<crate::Result<Option<bool>>> {
    let class = |e: &Expr| match e.node() {
        crate::Node::Opaque(c, _) if c.has(hooks::RICHCMP) => Some(c.clone()),
        _ => None,
    };
    let c = class(x).or_else(|| class(y))?;
    c.def().rich_compare(x, y, op)
}

/// An arithmetic operator a [`OpaqueKind::Number`] class implements.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumOp {
    Add,
    Mul,
}

/// The class of `e` if it is an instance of a user subclass of SymPy's
/// `Number` ([`OpaqueKind::Number`]).
#[inline]
pub(crate) fn number_class(e: &Expr) -> Option<&OpaqueClass> {
    match e.node() {
        crate::Node::Opaque(c, _) if c.is_number_class() => Some(c),
        _ => None,
    }
}

/// `float(e)` of an instance of a user subclass of `Number`:
/// `mlib.to_float(e._as_mpf_val(53))` (`Number.__float__`).
pub fn number_float(e: &Expr) -> Option<crate::Result<f64>> {
    let c = number_class(e)?;
    Some(
        c.def()
            .as_mpf_val(e, 53)?
            .map(|m| bela_mp::mpf::to_float(&m, bela_mp::Rnd::Down)),
    )
}

/// `e.is_comparable` as a user class's own class attribute sets it.
pub(crate) fn class_is_comparable(e: &Expr) -> Option<bool> {
    match e.node() {
        crate::Node::Opaque(c, _) => c.def().class_is_comparable(),
        _ => None,
    }
}

pub fn is_none(e: &Expr) -> bool {
    matches!(e.node(), crate::Node::Opaque(c, _) if c.def().is_none(e))
}

/// The behavior of a user-defined class, as its SymPy methods define it.
/// Every method has a default that leaves the expression as it is or the
/// fact unknown; the core only calls the hooks that [`ClassSpec::hooks`]
/// says the class defines.
pub trait OpaqueDef: Send + Sync {
    /// Host purity and host thread affinity are independent promises.
    fn is_pure(&self) -> bool {
        false
    }
    fn needs_host(&self) -> bool {
        true
    }

    /// Inherited associative base: false for Add, true for Mul. This is
    /// host type identity metadata, not a class-name heuristic.
    fn assoc_is_mul(&self) -> Option<bool> {
        None
    }

    /// Native matrix base of a host subclass, using that base's argument layout.
    fn matrix_class(&self) -> Option<crate::ext::ExtHead> {
        None
    }

    /// Native set base and argument layout of a real host subclass.
    /// This is type identity metadata, not default host mathematics.
    fn set_kind(&self) -> Option<crate::Compound> {
        None
    }

    /// The member of the set `e` that a host subclass of `Set` defines
    /// itself, by the first of `names` it has: a property, or a method
    /// called with `args`. `None` when it leaves them all to the engine,
    /// `Some(Ok(None))` for a result that isn't known. The elements of an
    /// `__iter__` come as a tuple.
    fn set_member(
        &self,
        _e: &Expr,
        _names: &[&'static str],
        _args: &[Expr],
    ) -> Option<crate::Result<Option<Expr>>> {
        None
    }

    /// The inherited native limits layout of a host subclass.
    fn limits_kind(&self) -> Option<crate::Compound> {
        None
    }

    /// Inherited And or Or layout of a host subclass.
    fn lattice_kind(&self) -> Option<crate::Compound> {
        None
    }

    /// Whether this held host value is Python None (not an evaluated Expr).
    fn is_none(&self, _e: &Expr) -> bool {
        false
    }

    /// Host type metadata for diagnostics (including module and qualname).
    /// `None` uses the engine's built-in class metadata.
    fn type_repr(&self) -> Option<String> {
        None
    }

    /// Python's `x <op> y`, where `x` or `y` is an instance of this class
    /// (with [`hooks::RICHCMP`]), with Python's operator dispatch: `None`
    /// for a relational result, else the truth value of the result.
    fn rich_compare(
        &self,
        _x: &Expr,
        _y: &Expr,
        _op: RichCmp,
    ) -> Option<crate::Result<Option<bool>>> {
        None
    }

    /// Host unary negation for Basic-only objects with their own arithmetic
    /// (and `-e` of a [`OpaqueKind::Number`]: its `__neg__`).
    /// `None` means that the operation is unsupported.
    fn negate(&self, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// The class's `_op_priority` (SymPy's `call_highest_priority`;
    /// `Expr`'s is 10).
    fn op_priority(&self) -> f64 {
        10.0
    }

    /// The `is_number` class attribute, when the user class sets it to a
    /// bool itself (SymPy then never computes it).
    fn class_is_number(&self) -> Option<bool> {
        None
    }

    /// The `is_comparable` class attribute, when the user class sets it
    /// to a bool itself (shadowing `Basic.is_comparable`).
    fn class_is_comparable(&self) -> Option<bool> {
        None
    }

    /// Python's `lhs <op> rhs`, with Python's operator dispatch (`lhs`'s
    /// method, then `rhs`'s reflected one), where `lhs` is an instance of
    /// this [`OpaqueKind::Number`] class: SymPy's `coeff += o` and
    /// `coeff *= o` in `Add.flatten` and `Mul.flatten` once the
    /// coefficient is such a number.
    fn number_op(&self, _lhs: &Expr, _rhs: &Expr, _op: NumOp) -> Option<crate::Result<Expr>> {
        None
    }

    /// `this.__radd__(other)` (or `__rmul__`), the reflected method of
    /// this class: a native number's `__add__` with an operand of a
    /// higher `_op_priority` defers to it (`call_highest_priority`).
    fn reflected_op(&self, _this: &Expr, _other: &Expr, _op: NumOp) -> Option<crate::Result<Expr>> {
        None
    }

    /// `e._as_mpf_val(prec)` of an instance of a [`OpaqueKind::Number`]
    /// class: `Number._eval_evalf`, `_as_mpf_op` and `__float__` use it.
    fn as_mpf_val(&self, _e: &Expr, _prec: i64) -> Option<crate::Result<bela_mp::Mpf>> {
        None
    }

    /// `p/q` of an instance of a user subclass of `Rational` that has
    /// them: `Integer.__add__` and `Rational.__mul__` read `other.p` and
    /// `other.q`.
    fn rational_value(&self, _e: &Expr) -> Option<crate::number::Number> {
        None
    }

    /// Host multiplication for Basic-only objects with their own arithmetic.
    fn multiply(&self, _e: &Expr, _other: &Expr, _reflected: bool) -> Option<crate::Result<Expr>> {
        None
    }

    /// `cls(*args)`: the class's own constructor, which may evaluate.
    /// `None` keeps the unevaluated node (SymPy's `Basic.__new__`).
    fn rebuild(&self, _ctx: &Context, _args: &[Expr]) -> Option<Expr> {
        None
    }

    /// `e` was just made unevaluated by the core, as SymPy's
    /// `Basic.__new__` makes an object when it rebuilds a node (`subs`,
    /// `xreplace`): a binding gives it a new object.
    fn constructed(&self, _e: &Expr) {}

    /// `old.func(*args)` for a class that overrides `func`.
    fn rebuild_from(&self, ctx: &Context, _old: &Expr, args: &[Expr]) -> Option<Expr> {
        self.rebuild(ctx, args)
    }

    /// `e._eval_is_<fact>()` (or a property `is_<fact>`).
    fn fact(&self, _e: &Expr, _fact: Fact) -> Option<bool> {
        None
    }

    /// `e._eval_subs(old, new)`.
    fn subs(&self, _e: &Expr, _old: &Expr, _new: &Expr) -> Option<Expr> {
        None
    }

    /// `e._eval_derivative(s)`; `None` leaves the derivative unevaluated.
    fn derivative(&self, _e: &Expr, _s: &Expr) -> Option<Expr> {
        None
    }

    /// `e._eval_expand_<hint>()`.
    fn expand(&self, _e: &Expr, _hint: &str) -> Option<Expr> {
        None
    }

    /// `e._eval_evalf(prec)` (binary precision).
    fn evalf(&self, _e: &Expr, _prec: u32) -> Option<Expr> {
        None
    }

    /// `e.as_real_imag()`.
    fn as_real_imag(&self, _e: &Expr) -> Option<(Expr, Expr)> {
        None
    }

    /// `e._eval_power(exp)`: the value of `e**exp`, or `None` for an
    /// unevaluated power.
    fn power(&self, _e: &Expr, _exp: &Expr) -> Option<Expr> {
        None
    }

    /// `e._eval_conjugate()`.
    fn conjugate(&self, _e: &Expr) -> Option<Expr> {
        None
    }

    /// `e._eval_adjoint()`.
    fn adjoint(&self, _e: &Expr) -> Option<Expr> {
        None
    }

    /// Arguments assigned by an extension constructor after its base
    /// constructor ran. For host-facing inspection only: these must not
    /// replace the immutable node's structural or hashing arguments.
    fn runtime_args(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }

    /// Structural binding metadata supplied by the host class.
    fn bound_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }

    /// `e.free_symbols`, when the class overrides it.
    fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }

    /// `e._sympystr(printer)`.
    fn str(&self, _e: &Expr) -> Option<String> {
        None
    }

    /// `e.name` when `e` is a hosted Predicate subclass. The dialect's
    /// ReprPrinter reads the attribute directly, not `_sympystr`.
    fn predicate_name(&self, _e: &Expr) -> Option<String> {
        None
    }

    /// `e._sympyrepr(printer)`.
    fn repr(&self, _e: &Expr) -> Option<String> {
        None
    }

    /// The host object's `repr`, when retained as raw argument data.
    /// This is distinct from SymPy's expression-tree `srepr` protocol.
    fn python_repr(&self, _e: &Expr) -> Option<crate::Result<String>> {
        None
    }

    /// The key of `cls(*args)._hashable_content()`, for a class that
    /// overrides it: instances with equal keys are equal. `None` keeps
    /// SymPy's default (the arguments).
    fn eq_key(&self, _ctx: &Context, _args: &[Expr]) -> Option<Expr> {
        None
    }

    /// For bindings that need their own object back.
    fn as_any(&self) -> &dyn std::any::Any;
}

/// The equality key of an instance of a class with [`hooks::KEYED`]: the
/// built-in class's own (`Tr`'s), else the class's.
pub(crate) fn eq_key(ctx: &Context, class: &OpaqueClass, args: &[Expr]) -> Option<Expr> {
    if let Some(k) = class.ext().and_then(|x| x.eq_key(ctx, class, args)) {
        return k;
    }
    class.def().eq_key(ctx, args)
}

/// Which SymPy base class a user class derives from, as far as the core
/// cares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpaqueKind {
    /// A `Basic` that is not an `Expr` (no assumptions of its own, not a
    /// number).
    Basic,
    /// An `Atom` that is not an `Expr`.
    Atom,
    /// An `Expr`: `is_number` when all its arguments are numbers.
    Expr,
    /// An `AtomicExpr` (never a number).
    AtomicExpr,
    /// A `NumberSymbol` (an `AtomicExpr` constant such as `hbar`): a
    /// number, as SymPy's own constants are.
    NumberSymbol,
    /// A `Number` (`is_Number`), such as PyTorch's `int_oo`: an atomic
    /// number whose arithmetic, comparisons and value are its own methods
    /// (see `docs/notes/foreign-number-subclasses.md`). `Add` and `Mul`
    /// take it as their coefficient ([`crate::build::num::Coeff::Foreign`]).
    Number,
}

impl OpaqueKind {
    /// Whether the class is an `AtomicExpr` (a `NumberSymbol` or `Number`
    /// too).
    pub fn is_atomic_expr(self) -> bool {
        matches!(
            self,
            OpaqueKind::AtomicExpr | OpaqueKind::NumberSymbol | OpaqueKind::Number
        )
    }
}

/// Hook bits of [`ClassSpec::hooks`].
pub mod hooks {
    /// The class has a constructor of its own (`cls(*args)` may evaluate).
    pub const REBUILD: u32 = 1 << 0;
    pub const SUBS: u32 = 1 << 1;
    pub const DERIVATIVE: u32 = 1 << 2;
    pub const EVALF: u32 = 1 << 3;
    pub const AS_REAL_IMAG: u32 = 1 << 4;
    pub const STR: u32 = 1 << 5;
    pub const REPR: u32 = 1 << 6;
    pub const EXPAND_BASIC: u32 = 1 << 7;
    pub const EXPAND_COMPLEX: u32 = 1 << 8;
    pub const EXPAND_LOG: u32 = 1 << 9;
    pub const EXPAND_MULTINOMIAL: u32 = 1 << 10;
    pub const EXPAND_MUL: u32 = 1 << 11;
    pub const EXPAND_POWER_BASE: u32 = 1 << 12;
    pub const EXPAND_POWER_EXP: u32 = 1 << 13;
    /// `_diff_wrt` is true: one can differentiate with respect to it.
    pub const DIFF_WRT: u32 = 1 << 14;
    /// A `LatticeOp`: printed with its arguments sorted.
    pub const LATTICE: u32 = 1 << 15;
    pub const POWER: u32 = 1 << 16;
    pub const CONJUGATE: u32 = 1 << 17;
    pub const FREE_SYMBOLS: u32 = 1 << 18;
    pub const BOUND_SYMBOLS: u32 = 1 << 27;
    /// The class defines rich comparisons of its own (`__lt__`, `__le__`,
    /// `__gt__` or `__ge__`): SymPy code comparing with Python operators
    /// (`x >= y` in `Min`/`Max`) reaches them.
    pub const RICHCMP: u32 = 1 << 28;
    pub const EXPAND_TRIG: u32 = 1 << 19;
    /// A `Boolean` subclass: logic functions accept it as an argument.
    pub const BOOLEAN: u32 = 1 << 20;
    /// A `Predicate` subclass (of `sympy.assumptions`).
    pub const PREDICATE: u32 = 1 << 21;
    /// `is_scalar` is false: `Derivative(e, e)` stays unevaluated rather
    /// than being 1.
    pub const NOT_SCALAR: u32 = 1 << 22;
    /// The class overrides `func`: rebuilding an instance with new
    /// arguments is `self.func(*args)`, not `cls(*args)`.
    pub const FUNC: u32 = 1 << 23;
    /// `_eval_adjoint`.
    pub const ADJOINT: u32 = 1 << 24;
    /// `_hashable_content`: equality and hash by a key of the arguments
    /// (see [`super::eq_key`]).
    pub const KEYED: u32 = 1 << 25;
    /// The instances share their first argument's facts (SymPy's
    /// `self._assumptions = expr._assumptions`): known facts of the
    /// argument are known of the instance.
    pub const DELEGATE_FACTS: u32 = 1 << 26;
    /// Any `_eval_expand_*` hook.
    pub const EXPAND_ANY: u32 = EXPAND_BASIC
        | EXPAND_COMPLEX
        | EXPAND_LOG
        | EXPAND_MULTINOMIAL
        | EXPAND_MUL
        | EXPAND_POWER_BASE
        | EXPAND_POWER_EXP
        | EXPAND_TRIG;
}

/// What the core knows about a user class.
#[derive(Clone, Debug)]
pub struct ClassSpec {
    /// The class name (`cls.__name__`).
    pub name: String,
    /// The first two items of `cls.class_key()`; the third is the name.
    pub class_key: (i64, i64),
    pub kind: OpaqueKind,
    /// The class's `precedence` attribute, if it has one.
    pub precedence: Option<u32>,
    /// The `is_<fact> = True/False` class attributes.
    pub given: Vec<(Fact, bool)>,
    /// The facts with an `_eval_is_<fact>` method, as a bit set over
    /// `Fact as u32`.
    pub fact_hooks: u64,
    /// See [`hooks`].
    pub hooks: u32,
}

/// A user-defined class. Classes compare by identity: two classes with the
/// same name are different (SymPy compares `type(self)`).
#[derive(Clone)]
pub struct OpaqueClass(Arc<ClassInner>);

struct ClassInner {
    id: u64,
    spec: ClassSpec,
    /// The deduced closure of the class assumptions (SymPy's
    /// `default_assumptions`).
    assumptions: Box<[(Fact, bool)]>,
    def: Box<dyn OpaqueDef>,
    /// See [`OpaqueClass::is_pure`].
    pure: std::sync::atomic::AtomicBool,
    /// Behaviour a subsystem attached (see [`crate::ext::opaque`]).
    ext: std::sync::OnceLock<&'static dyn crate::ext::OpaqueExt>,
    ext_flags: std::sync::atomic::AtomicU32,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl OpaqueClass {
    /// Register a class. Fails for inconsistent class assumptions.
    pub fn new(spec: ClassSpec, def: Box<dyn OpaqueDef>) -> crate::Result<OpaqueClass> {
        let assumptions = crate::assume::class_closure(&spec.given)?;
        Ok(OpaqueClass(Arc::new(ClassInner {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            spec,
            assumptions: assumptions.into(),
            def,
            pure: std::sync::atomic::AtomicBool::new(false),
            ext: std::sync::OnceLock::new(),
            ext_flags: std::sync::atomic::AtomicU32::new(0),
        })))
    }

    /// Attach a subsystem's behaviour (the first attachment wins; the flags
    /// are replaced, as a re-registration may change them).
    pub fn set_ext(&self, ext: &'static dyn crate::ext::OpaqueExt, flags: u32) {
        let _ = self.0.ext.set(ext);
        self.0.ext_flags.store(flags, Ordering::Release);
    }

    /// The behaviour a subsystem attached, if any.
    #[inline]
    pub fn ext(&self) -> Option<&'static dyn crate::ext::OpaqueExt> {
        self.0.ext.get().copied()
    }

    /// See [`crate::ext::opaque_flags`].
    #[inline]
    pub fn ext_flags(&self) -> u32 {
        self.0.ext_flags.load(Ordering::Acquire)
    }

    pub fn name(&self) -> &str {
        &self.0.spec.name
    }

    /// A process-unique identity.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    pub fn spec(&self) -> &ClassSpec {
        &self.0.spec
    }

    pub fn kind(&self) -> OpaqueKind {
        self.0.spec.kind
    }

    /// Whether instances are SymPy `Expr`s.
    pub fn is_expr(&self) -> bool {
        matches!(
            self.0.spec.kind,
            OpaqueKind::Expr
                | OpaqueKind::AtomicExpr
                | OpaqueKind::NumberSymbol
                | OpaqueKind::Number
        )
    }

    /// Whether instances are SymPy `Atom`s.
    pub fn is_atom(&self) -> bool {
        matches!(
            self.0.spec.kind,
            OpaqueKind::Atom
                | OpaqueKind::AtomicExpr
                | OpaqueKind::NumberSymbol
                | OpaqueKind::Number
        )
    }

    /// Whether this is a subclass of SymPy's `Number` (`is_Number`).
    pub fn is_number_class(&self) -> bool {
        self.0.spec.kind == OpaqueKind::Number
    }

    /// Whether this is a subclass of `Predicate`.
    pub fn is_predicate(&self) -> bool {
        self.has(hooks::PREDICATE)
    }

    pub fn has(&self, hook: u32) -> bool {
        self.0.spec.hooks & hook != 0
    }

    pub fn has_fact_hook(&self, f: Fact) -> bool {
        self.0.spec.fact_hooks >> (f as u32) & 1 != 0
    }

    /// The deduced class assumptions.
    pub fn assumptions(&self) -> &[(Fact, bool)] {
        &self.0.assumptions
    }

    pub fn def(&self) -> &dyn OpaqueDef {
        &*self.0.def
    }

    /// How many handles on the class there are (this one, the nodes of
    /// its instances, ...): 1 when this is the only one.
    pub fn holders(&self) -> usize {
        Arc::strong_count(&self.0)
    }

    /// Whether every hook promises an answer determined by its inputs,
    /// permitting memoization. Host bindings may opt in through
    /// `OpaqueDef::is_pure` before making instances, without granting
    /// permission to run the hooks on worker threads.
    pub fn is_pure(&self) -> bool {
        self.0.pure.load(Ordering::Relaxed) || self.def().is_pure()
    }

    /// A pure Python class still requires the caller's host lock.
    pub fn needs_host(&self) -> bool {
        // The original native-only promise must not call back into a host
        // merely to inspect the opt-in marker on a pool worker.
        if self.0.pure.load(Ordering::Relaxed) {
            return false;
        }
        self.def().needs_host() || !self.def().is_pure()
    }

    /// The legacy native-only promise: all hooks are pure AND may run
    /// without the host on any thread. Host purity alone must instead use
    /// `OpaqueDef::is_pure`, retaining `OpaqueDef::needs_host`.
    pub fn mark_pure(&self) {
        self.0.pure.store(true, Ordering::Relaxed);
    }
}

impl PartialEq for OpaqueClass {
    fn eq(&self, o: &Self) -> bool {
        self.0.id == o.0.id
    }
}

impl Eq for OpaqueClass {}

impl std::hash::Hash for OpaqueClass {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.id.hash(h);
    }
}

impl std::fmt::Debug for OpaqueClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OpaqueClass({:?}, {})", self.0.spec.name, self.0.id)
    }
}

impl Context {
    /// `Basic.__new__(cls, *args)`: the unevaluated instance.
    pub fn opaque(&self, class: &OpaqueClass, args: &[Expr]) -> crate::Result<Expr> {
        self.check_all(args)?;
        Ok(self.intern(crate::Node::Opaque(class.clone(), args.into())))
    }

    /// `Basic.__new__(cls, *args)` of a class whose `_hashable_content` is
    /// `key` rather than its arguments: equal to the instances with the
    /// same key (see `Context::intern_opaque_explicit_key`).
    pub fn opaque_keyed(
        &self,
        class: &OpaqueClass,
        args: &[Expr],
        key: &Expr,
    ) -> crate::Result<Expr> {
        self.check_all(args)?;
        self.check_all(std::slice::from_ref(key))?;
        Ok(self.intern_opaque_explicit_key(
            crate::Node::Opaque(class.clone(), args.into()),
            key.clone(),
        ))
    }

    /// `old.func(*args)`, the instance `old` of `class` rebuilt with new
    /// arguments: `cls(*args)` unless the class overrides `func`.
    pub(crate) fn opaque_rebuild_from(
        &self,
        class: &OpaqueClass,
        old: &[Expr],
        args: Vec<Expr>,
    ) -> Expr {
        // Nothing changed: the same instance, as SymPy's `xreplace` and
        // `subs` give back `self` (not a construction).
        if !class.has(hooks::FUNC | hooks::REBUILD) && old == args.as_slice() {
            return self.intern(crate::Node::Opaque(class.clone(), args.into()));
        }
        if class.has(hooks::FUNC) {
            let old = self.intern(crate::Node::Opaque(class.clone(), old.into()));
            if let Some(r) = class.def().rebuild_from(self, &old, &args) {
                if self.owns(&r) {
                    return r;
                }
            }
        }
        self.opaque_rebuild(class, args)
    }

    /// `cls(*args)`: through the class's constructor if it has one.
    #[doc(hidden)]
    pub fn opaque_rebuild(&self, class: &OpaqueClass, args: Vec<Expr>) -> Expr {
        // A subsystem's class without a constructor of a user's: its own,
        // natively.
        if class.ext_flags() & crate::ext::opaque_flags::NATIVE_NEW != 0
            && let Some(ext) = class.ext()
        {
            return ext.construct(self, class, args).unwrap_or_else(|err| {
                crate::build::defer_error(err);
                self.nan()
            });
        }
        if class.has(hooks::REBUILD) {
            if let Some(r) = class.def().rebuild(self, &args) {
                if self.owns(&r) {
                    return r;
                }
            }
        }
        if let Some(mul) = class.def().assoc_is_mul() {
            return self
                .assoc_subclass_constructor(class, args, mul, true)
                .unwrap_or_else(|error| {
                    crate::build::defer_error(error);
                    self.nan()
                });
        }
        let e = self.intern(crate::Node::Opaque(class.clone(), args.into()));
        class.def().constructed(&e);
        e
    }
}

#[cfg(test)]
#[path = "opaque/tests.rs"]
mod tests;
