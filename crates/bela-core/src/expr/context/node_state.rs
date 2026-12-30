//! Node layout and static construction summaries.

use super::*;

pub(crate) struct NodeInner {
    /// Hidden Boolean _argset traversal, a permutation of public args.
    /// Mutable just as Application-cached Boolean instances are in SymPy.
    pub(in crate::expr) bool_argset: Option<Box<std::sync::Mutex<Box<[u32]>>>>,
    pub(in crate::expr) hash: u64,
    pub(in crate::expr) ctx: Arc<CtxInner>,
    pub(in crate::expr) node: Node,
    /// The representative of the node's equality class, when that is
    /// another node (`None` when it is this one). Nodes that differ only in
    /// the given assumptions of their symbols (SymPy's `_assumptions_orig`)
    /// are distinct objects, as in SymPy, but equal, with the same hash.
    /// The first such node interned is the representative; the others
    /// keep it alive, so a class has one representative while it lives.
    pub(in crate::expr) anchor: Option<Expr>,
    /// An unevaluated sum or product with its arguments in the order given
    /// (see `Context::intern_ordered`).
    pub(in crate::expr) ordered: bool,
    /// AssocOp's commutativity instance slot, separate from structural equality.
    pub(in crate::expr) assoc_state: AssocState,
    /// Cached assumption facts; see `assume`.
    pub(in crate::expr) facts: std::sync::atomic::AtomicU64,
    /// See [`Expr::host_slot`].
    pub(in crate::expr) host: std::sync::atomic::AtomicPtr<()>,
    /// Whether the expression contains a symbol (computed at construction).
    pub(in crate::expr) has_symbols: bool,
    /// Whether the expression contains an instance of a user class.
    pub(in crate::expr) has_opaque: bool,
    /// Whether the expression contains an instance of a user class that
    /// isn't pure (see [`crate::opaque::OpaqueClass::is_pure`]).
    pub(in crate::expr) has_impure: bool,
    /// Whether evaluating the expression may call the host (see
    /// [`Expr::needs_host`]).
    pub(in crate::expr) needs_host: bool,
    /// Whether the expression contains an AccumulationBounds.
    pub(in crate::expr) has_accum: bool,
    /// Whether the expression contains `I`.
    pub(in crate::expr) has_i: bool,
    /// Whether the expression contains a `log`.
    pub(in crate::expr) has_log: bool,
    /// Whether the expression contains a `CRootOf` or `RootSum`.
    pub(in crate::expr) has_pure: bool,
    /// See [`Expr::numeric_arguments`].
    pub(in crate::expr) numeric_arguments: bool,
    /// Descendant flags collected in one pass.
    pub(in crate::expr) descendant_flags: u8,
    /// Whether the expression may not commute (see [`Expr::maybe_nc`]).
    pub(in crate::expr) maybe_nc: bool,
    /// See [`Expr::never_infinite`].
    pub(in crate::expr) never_infinite: bool,
    /// See [`Expr::class_rank_cell`].
    pub(in crate::expr) class_rank: std::sync::atomic::AtomicU8,
    /// See [`Expr::commutative_slot_cell`].
    pub(in crate::expr) commutative_slot: std::sync::atomic::AtomicU8,
    /// Whether the intern table files the node under its hash mixed with
    /// its class (see [`table_hash`]).
    pub(in crate::expr) class_hashed: bool,
    /// SymPy's order of the arguments of a sum or product, as a permutation
    /// of `node.args()`, computed on first use.
    pub(in crate::expr) sympy_order: std::sync::OnceLock<Box<[u32]>>,
    /// SymPy's `sort_key()`, computed on first use.
    pub(in crate::expr) sort_key: std::sync::OnceLock<crate::order::Key>,
}

impl Context {
    /// A new node of the equality class `class` (its own if None).
    pub(super) fn new_inner(
        &self,
        node: Node,
        hash: u64,
        ordered: bool,
        assoc_state: AssocState,
        class: Option<Expr>,
        class_hashed: bool,
    ) -> Arc<NodeInner> {
        if class.is_some() {
            // Before the node is published (see `variants_alive`).
            VARIANTS.fetch_add(1, Relaxed);
        }
        self.new_inner_(node, hash, ordered, assoc_state, class, class_hashed)
    }

    fn new_inner_(
        &self,
        node: Node,
        hash: u64,
        ordered: bool,
        assoc_state: AssocState,
        class: Option<Expr>,
        class_hashed: bool,
    ) -> Arc<NodeInner> {
        // An applied undefined function is never a number (SymPy's
        // AppliedUndef has is_number False), even without symbolic arguments.
        // So is an instance of a user class that is not an Expr, or an
        // AtomicExpr (SymPy's `is_number` is False for both).
        let has_symbols = match &node {
            // A user class's own `is_number = True/False` class attribute.
            Node::Opaque(c, _) if c.def().class_is_number().is_some() => {
                c.def().class_is_number() == Some(false)
            }
            // `ExprWithLimits.is_number`: whether it has free symbols.
            Node::Compound(k, a) if k.has_limits() => {
                !crate::build::concrete::limits_free_symbols(a).is_empty()
            }
            // `CRootOf.free_symbols` is empty; a `RootSum`'s generator
            // and its `Lambda`'s variable are bound.
            Node::Compound(Compound::CRootOf, _) => false,
            Node::Compound(Compound::RootSum, a) => crate::ext::polys::rootsum_has_free_symbols(a),
            // A matrix is never a number (`MatrixExpr.is_number = False`).
            Node::Opaque(c, _)
                if c.def()
                    .matrix_class()
                    .is_some_and(|h| crate::ext::family(h.family).is_matrix(h)) =>
            {
                true
            }
            // Indexed classes advertise is_Atom but inherit Expr.is_number.
            Node::Opaque(c, a) if crate::indexed::class_kind(c).is_some() => {
                a.iter().any(|a| a.0.has_symbols)
            }
            // An application of a defined function is a number with
            // numeric arguments (`Expr.is_number`).
            Node::Apply(h, a) if !h.is_undefined() => a.iter().any(|a| a.0.has_symbols),
            _ => {
                matches!(node, Node::Symbol(_) | Node::Apply(..))
                    || matches!(&node, Node::Opaque(c, _) if !matches!(
                        c.kind(),
                        crate::opaque::OpaqueKind::Expr
                            | crate::opaque::OpaqueKind::NumberSymbol
                            | crate::opaque::OpaqueKind::Number
                    ))
                    || matches!(&node, Node::Compound(k, _) if k.is_vector()
                        && crate::vector_class::not_a_number(*k))
                    || matches!(
                        &node,
                        Node::Compound(Compound::Ext(h), _)
                            if h.has(crate::ext::flags::NOT_A_NUMBER)
                    )
                    || node.args().iter().any(|a| a.0.has_symbols)
            }
        };
        let has_opaque =
            matches!(node, Node::Opaque(..)) || node.args().iter().any(|a| a.0.has_opaque);
        let has_impure = matches!(&node, Node::Opaque(c, _) if !c.is_pure())
            || matches!(&node, Node::Apply(h, _) if !h.is_undefined() && h.def().is_some_and(|d| !d.is_pure()))
            || matches!(&node, Node::Symbol(s) if s.subclass().is_some_and(|c| !c.is_pure()))
            || node.args().iter().any(|a| a.0.has_impure);
        // Host affinity is independent of purity: a pure Python class or
        // function still needs the caller's lock. Only the separate native
        // thread-safety promise permits worker execution (`crate::par`).
        let needs_host = has_impure
            || match &node {
                Node::Apply(h, _) => h.needs_host(),
                Node::Opaque(c, _) => c.needs_host(),
                Node::Symbol(s) => s.subclass().is_some_and(|c| c.needs_host()),
                _ => false,
            }
            || node.args().iter().any(|a| a.0.needs_host);
        let has_accum = matches!(node, Node::Compound(Compound::AccumBounds, _))
            || node.args().iter().any(|a| a.0.has_accum);
        let has_i = matches!(node, Node::Special(Special::ImaginaryUnit))
            || node.args().iter().any(|a| a.0.has_i);
        let has_log =
            matches!(node, Node::Func(Func::Log, _)) || node.args().iter().any(|a| a.0.has_log);
        let has_pure = matches!(
            node,
            Node::Compound(Compound::CRootOf | Compound::RootSum, _)
        ) || node.args().iter().any(|a| a.0.has_pure);
        // From the answers of the arguments, so that a query of a deep
        // expression doesn't walk all levels below it.
        let numeric_arguments = !has_symbols
            && match &node {
                // Meijer G overrides `is_number` to use only free symbols.
                Node::Func(Func::Meijerg, _) => true,
                Node::Func(..) | Node::Compound(Compound::RootSum, _) => {
                    node.args().iter().all(crate::assume::is_number)
                }
                // An AccumulationBounds is no number; RootSum also keeps
                // nonnumeric arguments.
                Node::Add(_) | Node::Mul(_) | Node::Pow(_) if has_accum || has_pure => {
                    node.args().iter().all(crate::assume::is_number)
                }
                _ => true,
            };
        let descendant_flags = node.args().iter().fold(
            match &node {
                Node::Compound(Compound::Subs, _) => HAS_SUBS,
                Node::Symbol(s) => {
                    let known = |fact| s.assumptions().iter().find(|(f, _)| *f == fact);
                    // Declared infinite, or an extended real not known finite.
                    let extended = match known(crate::assume::Fact::Finite) {
                        Some((_, finite)) => !finite,
                        None => known(crate::assume::Fact::ExtendedReal).is_some_and(|(_, v)| *v),
                    };
                    let units = s.quantity_kind().is_some();
                    (u8::from(units) * HAS_UNITS) | (u8::from(extended) * HAS_EXTENDED_SYMBOL)
                }
                Node::Compound(Compound::Ext(h), _)
                    if h.family == crate::ext::families::NATIVE_UNITS =>
                {
                    HAS_UNITS
                }
                _ => 0,
            },
            |flags, child| flags | child.0.descendant_flags,
        );
        let never_infinite = never_infinite(&node);
        // Whether the expression may not commute: it is or contains an
        // instance of a user class, a noncommutative symbol or an
        // application of a noncommutative function.
        let commutative = (crate::assume::Fact::Commutative, true);
        let maybe_nc = match &node {
            Node::Opaque(..) => true,
            Node::Symbol(s) => !s.assumptions().contains(&commutative),
            Node::Apply(h, _) => !h.assumptions().contains(&commutative),
            // A matrix doesn't commute.
            // UnevaluatedExpr, Limit and Order have no known commutativity;
            // nor do the codegen classes that are `Expr`s (`FunctionCall`, ...).
            Node::Compound(Compound::UnevaluatedExpr | Compound::Limit | Compound::Order, _) => {
                true
            }
            // An extension class whose commutativity is a class attribute
            // (the tensor classes and array expressions: not known to commute;
            // an `ArrayElement` commutes by its facts).
            Node::Compound(Compound::Ext(h), _)
                if h.has(crate::ext::flags::FIXED_COMMUTATIVITY) =>
            {
                h.has(crate::ext::flags::MAYBE_NC)
            }
            // A Piecewise with a `true`/`false`, relational or logic piece:
            // a Boolean's `is_commutative` is None, and `Mul.flatten` keeps
            // such a factor (and its powers) in the noncommutative part.
            Node::Func(crate::expr::Func::Piecewise, pairs) => pairs.iter().any(|p| {
                matches!(p.node(), Node::Compound(Compound::ExprCondPair, a)
                if match a[0].node() {
                    Node::Special(s) => s.is_boolean(),
                    Node::Compound(k, _) => k.is_boolean(),
                    _ => false,
                })
            }),
            // The vector classes without `is_commutative = True`.
            Node::Compound(k, _) => {
                k.is_vector_expr() && !crate::vector_class::commutative_class(*k)
            }
            _ => false,
        } || node.args().iter().any(|a| a.0.maybe_nc);
        let maybe_nc = match assoc_state {
            AssocState::Commutative(value) => value != Some(true),
            _ => maybe_nc,
        };
        let bool_argset = matches!(
            &node,
            Node::Compound(
                Compound::And | Compound::Or | Compound::Xor | Compound::Equivalent,
                _
            )
        )
        .then(|| Box::new(std::sync::Mutex::new(Box::<[u32]>::default())));
        Arc::new(NodeInner {
            hash,
            ctx: self.0.clone(),
            node,
            ordered,
            facts: std::sync::atomic::AtomicU64::new(0),
            host: std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()),
            anchor: class,
            has_symbols,
            has_opaque,
            has_impure,
            needs_host,
            has_accum,
            has_i,
            has_log,
            has_pure,
            numeric_arguments,
            descendant_flags,
            maybe_nc,
            never_infinite,
            class_rank: std::sync::atomic::AtomicU8::new(u8::MAX),
            commutative_slot: std::sync::atomic::AtomicU8::new(u8::MAX),
            assoc_state,
            class_hashed,
            sympy_order: std::sync::OnceLock::new(),
            sort_key: std::sync::OnceLock::new(),
            bool_argset,
        })
    }
}

/// Whether no assumption query can conclude that an expression of `node`
/// is infinite (see [`Expr::never_infinite`]), from the bits of its
/// arguments. Conservative: anything not listed here may be infinite.
///
/// Soundness: the listed nodes are built from finite constants and from
/// symbols that are either assumption-free or known finite, by operations
/// with no poles (sums, products, powers with a nonnegative rational
/// exponent or a positive constant base, and the entire functions `sin`,
/// `cos`, `exp`, `sinh`, `cosh`). Giving every symbol a finite value
/// consistent with its assumptions gives such an expression a finite value,
/// so a deduction that is true for every value cannot find it infinite.
/// Directly, the finite and infinite handlers of these classes conclude
/// infinite only from an infinite argument or a zero base under a negative
/// exponent, which these rules exclude. A property test checks the bit
/// against the full query (bela-engine's `zero_product_finiteness` test).
/// Unevaluated poles such as `Pow(0, -1)`, `log(0)` or `tan(pi/2)`, user
/// classes, user functions and symbol subclasses are never listed.
fn never_infinite(node: &Node) -> bool {
    let args = || node.args().iter().all(|a| a.0.never_infinite);
    match node {
        Node::Number(_) => true,
        Node::Special(s) => matches!(
            s,
            Special::ImaginaryUnit
                | Special::Pi
                | Special::E
                | Special::EulerGamma
                | Special::Catalan
                | Special::GoldenRatio
                | Special::TribonacciConstant
        ),
        Node::Symbol(s) => {
            let facts = s.assumptions();
            s.subclass().is_none()
                && (facts.contains(&(crate::assume::Fact::Finite, true))
                    || facts
                        .iter()
                        .all(|(f, _)| *f == crate::assume::Fact::Commutative))
        }
        Node::Add(_) | Node::Mul(_) => args(),
        Node::Pow([b, e]) => {
            let nonnegative_exponent = match e.as_number() {
                Some(n @ crate::Number::Integer(_)) => !n.is_negative(),
                Some(n @ crate::Number::Rational(_)) => n.is_positive(),
                _ => false,
            };
            let positive_base = match b.node() {
                Node::Number(n @ (crate::Number::Integer(_) | crate::Number::Rational(_))) => {
                    n.is_positive()
                }
                Node::Special(Special::E | Special::Pi) => true,
                _ => false,
            };
            (nonnegative_exponent && b.0.never_infinite) || (positive_base && e.0.never_infinite)
        }
        Node::Func(Func::Sin | Func::Cos | Func::Exp | Func::Sinh | Func::Cosh, _) => args(),
        _ => false,
    }
}
