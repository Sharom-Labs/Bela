//! The behaviour of extension families, registered at runtime.

use std::sync::OnceLock;

use super::{ExtHead, FamilyId};
use crate::build::matching::Repl;
use crate::expr::{Context, Expr};
use crate::rewrite::Target;

/// A `.shape` attribute: `None` when the object has none, `Some(None)` when
/// it has one but the shape is unknown.
pub type ShapeAttr = Option<Option<Vec<Expr>>>;

/// How `count_ops` counts an instance that is not an `Expr`
/// ([`ExtFamily::count_ops`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CountOps {
    /// An iterable: the operations of its items (`Point`).
    Items,
    /// A `Basic`: each node with arguments once, under its class name.
    Nodes,
}

/// What the kernel asks of a family's classes. Every method but `name` has
/// a default meaning "the class does not override this". Head flags gate the
/// operation hooks; ungated queries (such as bound variables) preserve generic
/// behaviour by default.
pub trait ExtFamily: Send + Sync + 'static {
    /// The SymPy class name of `head`.
    fn name(&self, head: ExtHead) -> &'static str;

    /// `base**exp` for a base whose head has [`flags::POWER`].
    ///
    /// [`flags::POWER`]: crate::ext::flags::POWER
    fn power(&self, _cx: &Context, _base: &Expr, _exp: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// `cls(*args)`: rebuild a node of this family with new arguments.
    fn rebuild(&self, cx: &Context, head: ExtHead, args: Vec<Expr>) -> crate::Result<Expr>;

    /// `e._eval_subs(old, new)` (flag `SUBS`); `None` when it does not
    /// handle this substitution.
    fn subs(
        &self,
        _cx: &Context,
        _e: &Expr,
        _old: &Expr,
        _new: &Expr,
    ) -> Option<crate::Result<Option<Expr>>> {
        None
    }

    /// `e._eval_evalf(prec)` (flag `EVALF`); the inner `None` is a failed
    /// evaluation.
    fn evalf(&self, _cx: &Context, _e: &Expr, _prec: i64) -> Option<Option<Expr>> {
        None
    }

    /// `e._eval_simplify()` (flag `SIMPLIFY`).
    fn simplify(&self, _cx: &Context, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// `e.doit()` with the arguments already evaluated (flag `DOIT`).
    fn doit(&self, _cx: &Context, _e: &Expr, _args: Vec<Expr>) -> Option<crate::Result<Expr>> {
        None
    }

    /// The class's default assumptions (`default_assumptions`), seeded into
    /// a node's facts; `None` for the generic seeding of compound nodes.
    fn facts(&self, _head: ExtHead) -> Option<&'static [(crate::assume::Fact, bool)]> {
        None
    }

    /// `e._eval_derivative(s)` (flag `DERIVATIVE`).
    fn derivative(&self, _cx: &Context, _e: &Expr, _s: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// The module defining the class (`type(e).__module__`), when the
    /// kernel's diagnostics should name it.
    fn module(&self, _head: ExtHead) -> Option<&'static str> {
        None
    }

    /// `Sum.doit(deep=deep)` of a `Sum` subclass (flag `SUM`).
    fn limits_doit(&self, _cx: &Context, _e: &Expr, _deep: bool) -> Option<crate::Result<Expr>> {
        None
    }

    /// `e.shape`, when the class defines it.
    fn shape(&self, _e: &Expr) -> Option<crate::Result<ShapeAttr>> {
        None
    }

    /// The class's MRO by class names (`type(e).__mro__`), for printers
    /// that dispatch on it; `None` for `[name, "Basic"]`.
    fn mro(&self, _head: ExtHead) -> Option<Vec<&'static str>> {
        None
    }

    /// `pat.matches(expr, repl_dict, old)` (flag `MATCHES`).
    fn matches(
        &self,
        _pat: &Expr,
        _expr: &Expr,
        _repl: &Repl,
        _old: bool,
    ) -> Option<crate::Result<Option<Repl>>> {
        None
    }

    /// `e._eval_rewrite_as_<target>(*args)` (flag `REWRITE`); `None` when the
    /// class has no such method.
    fn rewrite(
        &self,
        _e: &Expr,
        _target: Target,
        _args: &[Expr],
    ) -> Option<crate::Result<Option<Expr>>> {
        None
    }

    /// `Add(*args)` with a term flagged `ADD_POSTPROCESS`.
    fn postprocess_add(&self, _cx: &Context, _args: Vec<Expr>) -> crate::Result<Expr> {
        Err(unflagged("postprocess_add"))
    }

    /// `Mul(*args)` with a factor flagged `MUL_POSTPROCESS`.
    fn postprocess_mul(&self, _cx: &Context, _args: Vec<Expr>) -> crate::Result<Expr> {
        Err(unflagged("postprocess_mul"))
    }

    /// `union_sets(a, b)` for an instance `a` (flag `SET`): `None` when the
    /// family registers no rule, else the rule's result (`None` if it does
    /// not apply).
    fn union_sets(
        &self,
        _cx: &Context,
        _a: &Expr,
        _b: &Expr,
    ) -> Option<crate::Result<Option<Vec<Expr>>>> {
        None
    }

    /// `intersection_sets(a, b)` for an instance `a` (flag `SET`), as
    /// [`ExtFamily::union_sets`].
    fn intersection_sets(
        &self,
        _cx: &Context,
        _a: &Expr,
        _b: &Expr,
    ) -> Option<crate::Result<Option<Expr>>> {
        None
    }

    /// `s._contains(other)` for an instance `s` (flag `SET`).
    fn set_contains(&self, _cx: &Context, _s: &Expr, _other: &Expr) -> Option<crate::Result<bool>> {
        None
    }

    /// How `count_ops` counts an instance that is not an `Expr`; `None` for
    /// the generic counting of a `Basic`.
    fn count_ops(&self, _head: ExtHead) -> Option<CountOps> {
        None
    }

    /// Whether `simplify` treats an instance as a `Tuple`, simplifying its
    /// arguments (the entities of `sympy.geometry` that are not sets).
    fn simplify_args(&self, _head: ExtHead) -> bool {
        false
    }

    // prep-seriesout
    /// Bound variables removed from the union of the public arguments' symbols.
    /// None preserves Basic's generic free-symbol calculation.
    fn bound_variables(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }

    /// A class's leading term, when it overrides the generic asymptotic rule.
    fn leading_term(&self, _cx: &Context, _e: &Expr, _x: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    // prep-matrices2
    /// The class's `is_Matrix` attribute, without allocating a head flag bit.
    fn is_matrix(&self, _head: ExtHead) -> bool {
        false
    }

    /// An entry of a certified orthogonal matrix. Returns the common source,
    /// its dimension, this entry's row-major index and the sign of its
    /// determinant (±1). Consumers must check the entire dense layout before
    /// using the certificate; a slice or a modified entry is not certified.
    fn orthogonal_entry<'a>(&self, _entry: &'a Expr) -> Option<(&'a Expr, usize, usize, i8)> {
        None
    }

    /// Matrix symbols/elements treated as symbolic differentiation variables.
    fn is_symbol_like(&self, _head: ExtHead) -> bool {
        false
    }

    /// Whether the class inherits `Add`'s structural rules.
    fn is_add(&self, _head: ExtHead) -> bool {
        false
    }

    /// Whether the class inherits `Mul`'s structural rules.
    fn is_mul(&self, _head: ExtHead) -> bool {
        false
    }

    /// A class-specific `Basic.class_key` prefix.
    fn class_key(&self, _head: ExtHead) -> Option<(i64, i64)> {
        None
    }

    /// The class's kind, when not determined by a generic head flag.
    fn kind(&self, _e: &Expr) -> Option<crate::kind::Kind> {
        None
    }

    /// A class's own free symbols (rather than the union of its arguments').
    fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }

    /// An explicit `_diff_wrt` override, independent of derivative support.
    fn diff_wrt(&self, _head: ExtHead) -> Option<bool> {
        None
    }

    /// An indexed scalar treated atomically by pivot predicates.
    fn is_pivot_atom(&self, _head: ExtHead) -> bool {
        false
    }

    /// A structural code-generation token implemented by this family.
    fn token_class(&self, _head: ExtHead) -> Option<super::ClassId> {
        None
    }

    /// Constructor postprocessors with a lower value run first. Existing
    /// tensor postprocessors retain priority over the matrix postprocessor.
    fn postprocess_priority(&self) -> u8 {
        0
    }

    /// `_get_zero_with_shape_like` for shape-carrying objects.
    fn zero_like(&self, _cx: &Context, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// Apply a scalar operation independently to an explicit object's entries.
    fn elementwise(
        &self,
        _cx: &Context,
        _e: &Expr,
        _f: &mut dyn FnMut(&Expr) -> crate::Result<Expr>,
    ) -> Option<crate::Result<Expr>> {
        None
    }

    /// The class's `_eval_is_eq` rule, including a scalar on the other side.
    fn is_eq(&self, _lhs: &Expr, _rhs: &Expr) -> Option<bool> {
        None
    }

    /// Unary negation respecting the class's arithmetic operators.
    fn negate(&self, _cx: &Context, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// The class's distributive expansion.
    fn expand(&self, _cx: &Context, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// A scalar function's class-specific evaluation (involutions, exp, Abs).
    fn eval_func(&self, _cx: &Context, _f: crate::Func, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// The pair returned by `as_real_imag`.
    fn as_real_imag(&self, _cx: &Context, _e: &Expr) -> Option<crate::Result<(Expr, Expr)>> {
        None
    }

    /// Class-specific modulo, with either operand belonging to the family.
    fn modulo(&self, _cx: &Context, _a: &Expr, _b: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// `doit` hints that retain the node without visiting its children.
    fn doit_skip_children(&self, _e: &Expr) -> bool {
        false
    }

    /// Construct a symbolic power without evaluating its matrix algorithm.
    fn power_node(&self, _cx: &Context, _base: &Expr, _exp: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    /// Sequence-protocol indexing of a shape-carrying object.
    fn getitem_flat(&self, _e: &Expr, _index: &Expr) -> Option<crate::Result<Expr>> {
        None
    }

    // prep-classes: neutral class/shape protocols, no owner enum in K.
    fn hides_sympy_args(&self, _head: ExtHead) -> bool {
        false
    }
    fn is_boolean(&self, _head: ExtHead) -> bool {
        false
    }
    fn seed_facts(&self, _e: &Expr) -> Option<Vec<(crate::assume::Fact, bool)>> {
        None
    }
    /// None: no handler; Some(None): handler answered unknown.
    fn fact(&self, _e: &Expr, _f: crate::assume::Fact) -> Option<Option<bool>> {
        None
    }
    fn is_random_symbol(&self, _head: ExtHead) -> bool {
        false
    }
    fn has_getitem(&self, _head: ExtHead) -> bool {
        false
    }
    /// Structural class identity can differ from the arithmetic implementation.
    fn arithmetic_family(&self, head: ExtHead) -> FamilyId {
        head.family
    }
}

/// A required hook missing for a class whose flag says it has it.
fn unflagged(hook: &str) -> crate::Error {
    debug_assert!(false, "{hook} of a family that does not define it");
    crate::Error::Type(format!("{hook} of a family that does not define it"))
}

/// The structural extension head of an expression.
#[inline]
pub fn head(e: &Expr) -> Option<ExtHead> {
    match e.node() {
        crate::Node::Compound(crate::Compound::Ext(h), _) => Some(*h),
        crate::Node::Opaque(c, args) if args.len() == 3 => c.def().matrix_class(),
        _ => None,
    }
}

/// Choose a constructor postprocessor without making its priority depend on
/// the operand order. Tensors preceded matrices before both became families.
pub fn postprocessor(args: &[Expr], flag: u32) -> Option<&'static dyn ExtFamily> {
    args.iter()
        .filter_map(|e| flagged(e, flag).map(|(family, _)| family))
        .min_by_key(|family| family.postprocess_priority())
}

/// The family behaviour of `e`'s head when it has `flag`.
#[inline]
pub fn flagged(e: &Expr, flag: u32) -> Option<(&'static dyn ExtFamily, ExtHead)> {
    // A shaped class can use another family's arithmetic while retaining its
    // own representation, class identity, facts and shape readers.
    if let Some(h) = head(e) {
        let arithmetic = family(h.family).arithmetic_family(h);
        if arithmetic != h.family
            && matches!(
                flag,
                super::flags::POWER | super::flags::ADD_POSTPROCESS | super::flags::MUL_POSTPROCESS
            )
        {
            let target = ExtHead::new(arithmetic, 0, flag);
            return Some((family(arithmetic), target));
        }
    }
    head(e)
        .filter(|h| h.has(flag))
        .map(|h| (family(h.family), h))
}

const SLOTS: usize = 128;

static FAMILIES: [OnceLock<&'static dyn ExtFamily>; SLOTS] = [const { OnceLock::new() }; SLOTS];

/// Register a family's behaviour (idempotent; the first registration wins).
pub fn register(id: FamilyId, family: &'static dyn ExtFamily) {
    let _ = FAMILIES[usize::from(id.0)].set(family);
}

/// The behaviour of family `id`. A node of a family exists only after the
/// family's code ran (which registers it), so the stub below is reached only
/// by a missing registration.
#[inline]
pub fn family(id: FamilyId) -> &'static dyn ExtFamily {
    match FAMILIES.get(usize::from(id.0)).and_then(OnceLock::get) {
        Some(f) => *f,
        None if id == super::families::MAT => &crate::matrix_node::ExplicitFamily,
        None if id == super::families::NATIVE_UNITS => &crate::dimension::units::UnitFamily,
        None => {
            let _ = missing_family(id);
            &Unregistered
        }
    }
}

#[cold]
fn missing_family(id: FamilyId) -> crate::Error {
    let owner = match id {
        super::families::UNITS | super::families::CONTROL | super::families::SECOND_QUANT => {
            "bela-physics"
        }
        super::families::ARR_EXPR | super::families::TENS => "bela-tensor",
        super::families::SERIES => "bela-series",
        super::families::GEOM => "bela-geometry",
        super::families::MAT => "bela-matrices",
        super::families::STATS => "bela-stats",
        super::families::CODEGEN => "bela-codegen",
        _ => "the extension family owner",
    };
    super::required::missing(owner, &format!("extension family {}", id.0))
}

struct Unregistered;

impl ExtFamily for Unregistered {
    fn name(&self, head: ExtHead) -> &'static str {
        let _ = missing_family(head.family);
        "UnregisteredExtension"
    }

    fn rebuild(&self, _cx: &Context, head: ExtHead, _args: Vec<Expr>) -> crate::Result<Expr> {
        Err(missing_family(head.family))
    }
}
