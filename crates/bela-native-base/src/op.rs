//! Operation descriptors.
//!
//! An [`Op`] is declared once, as a `static`, with `const` constructors:
//!
//! ```ignore
//! pub static LIMIT: Op = Op::function("limit", "sympy.series.limits.limit",
//!     &[pos("e", Ty::Expr), pos("z", Ty::Expr), pos("z0", Ty::Expr),
//!       opt("dir", Ty::Any, Lit::Str("+"))],
//!     Ty::Expr, limit);
//! ```
//!
//! Both adapters iterate [`crate::OPS`]: the Python adapter makes one
//! builtin function (or method descriptor) per op, with
//! [`Op::text_signature`] as its `__text_signature__` and SymPy's docstring
//! (by [`Op::sympy`]); the C adapter looks ops up by [`Op::name`] (or an
//! alias) for `bela_op_find` / `bela_op_call`.

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::value::Value;

/// How a parameter binds (Python's parameter kinds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Positional or keyword.
    Positional,
    /// Positional-only (before `/`). Appended C metadata kind 4.
    PositionalOnly,
    /// Keyword-only (after `*` or `*args`).
    KeywordOnly,
    /// `*args`.
    VarArgs,
    /// `**kwargs`: an option bag, kept in call order.
    VarKwargs,
}

/// What a parameter accepts, and how a kernel reads it. Conversion is lazy
/// (the kernel converts in SymPy's order, so the first error is SymPy's);
/// the type picks the conversion and documents the C value to pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    /// Anything SymPy's `sympify` accepts (a string is parsed).
    Expr,
    /// A SymPy object or a Python number, converted without parsing
    /// (SymPy calls that take already-sympified arguments).
    Basic,
    /// Any value; the kernel inspects it (a direction string or Symbol).
    Any,
    /// Any value, read by its truth (`bool(v)`).
    Truthy,
    /// A Python `int`.
    Int,
    /// A Python `str`.
    Str,
    /// A callable (called back by the engine), or None.
    Callable,
    /// An explicit matrix (the receiver of a matrix method).
    Matrix,
}

impl Ty {
    pub const fn name(self) -> &'static str {
        match self {
            Ty::Expr => "expr",
            Ty::Basic => "basic",
            Ty::Any => "any",
            Ty::Truthy => "truthy",
            Ty::Int => "int",
            Ty::Str => "str",
            Ty::Callable => "callable",
            Ty::Matrix => "matrix",
        }
    }
}

/// A default value, `const`-constructible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lit {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'static str),
    /// A named native default (SymPy's `_iszero`), see [`Value::Builtin`].
    Name(&'static str),
    /// `()`.
    EmptyTuple,
    /// An immutable tuple of literal defaults, materialized by either adapter.
    Tuple(&'static [Lit]),
    /// `[]` (a new list per call).
    EmptyList,
    /// `{}` (a new dict per call).
    EmptyDict,
    /// A default the source captured when it defined the function (G28,
    /// contract A7.9): `element_kind=NumberKind` holds the object
    /// `module.name` named then, whatever the global names later. Resolved
    /// once per process (with a runtime, from the module when its class is
    /// installed; natively the named default), see
    /// [`crate::object::defaults`].
    Captured(&'static str, &'static str),
    /// A mutable `{}` default made once (G28): every call that omits it
    /// gets the same dict (`SymbolicSystem`'s `output_eqns={}`). The label
    /// (the parameter's qualified name) names that one object.
    SharedDict(&'static str),
    /// A mutable `[]` default made once, as [`Lit::SharedDict`].
    SharedList(&'static str),
}

/// Named immutable expression defaults shared by both adapter materializers.
/// Keep the Interval node distinct from the equal Reals singleton.
pub fn expression_default(
    core: &bela_core::Context,
    name: &str,
) -> Option<bela_core::Result<bela_core::Expr>> {
    match name {
        "S.Zero" => Some(Ok(core.integer(0))),
        "Integers" => Some(Ok(core.set_singleton(bela_core::Compound::Integers))),
        "Interval(-oo, oo)" => Some(core.interval(
            &core.special(bela_core::Special::NegativeInfinity),
            &core.special(bela_core::Special::Infinity),
            true,
            true,
        )),
        _ => None,
    }
}

impl Lit {
    pub fn value(self) -> Value {
        match self {
            Lit::None => Value::None,
            Lit::Bool(b) => Value::Bool(b),
            Lit::Int(i) => Value::int(i),
            Lit::Float(x) => Value::Float(x),
            Lit::Str(s) => Value::str(s),
            Lit::Name(n) => Value::Builtin(n),
            Lit::EmptyTuple => Value::Tuple(vec![]),
            Lit::Tuple(items) => Value::Tuple(items.iter().map(|item| item.value()).collect()),
            Lit::EmptyList => Value::List(vec![]),
            Lit::EmptyDict => Value::Dict(vec![]),
            Lit::Captured(module, name) => crate::object::defaults::captured(module, name),
            Lit::SharedDict(label) => crate::object::defaults::shared_dict(label),
            Lit::SharedList(label) => crate::object::defaults::shared_list(label),
        }
    }

    /// Python's `repr` of the default, as `inspect.signature` shows it.
    pub fn repr(self) -> String {
        match self {
            Lit::None => "None".into(),
            Lit::Bool(b) => if b { "True" } else { "False" }.into(),
            Lit::Int(i) => i.to_string(),
            Lit::Float(x) => {
                let text = format!("{x:?}");
                if let Some((mantissa, exponent)) = text.split_once('e') {
                    let exponent: i32 = exponent.parse().expect("float exponent");
                    format!("{mantissa}e{exponent:+03}")
                } else if x.is_nan() {
                    "nan".into()
                } else {
                    text
                }
            }
            Lit::Str(s) => format!("'{s}'"),
            Lit::Name("S.Zero") => "0".into(),
            Lit::Name(n) => n.into(),
            Lit::EmptyTuple => "()".into(),
            Lit::Tuple(items) => {
                let mut body = items
                    .iter()
                    .map(|item| item.repr())
                    .collect::<Vec<_>>()
                    .join(", ");
                if items.len() == 1 {
                    body.push(',');
                }
                format!("({body})")
            }
            Lit::EmptyList => "[]".into(),
            Lit::EmptyDict | Lit::SharedDict(_) => "{}".into(),
            Lit::SharedList(_) => "[]".into(),
            Lit::Captured(_, name) => name.into(),
        }
    }
}

/// One parameter.
#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub name: &'static str,
    pub kind: Kind,
    pub ty: Ty,
    /// None: required.
    pub default: Option<Lit>,
}

/// A required positional-or-keyword parameter.
pub const fn pos(name: &'static str, ty: Ty) -> Param {
    Param {
        name,
        kind: Kind::Positional,
        ty,
        default: None,
    }
}

/// A required positional-only parameter.
pub const fn posonly(name: &'static str, ty: Ty) -> Param {
    Param {
        name,
        kind: Kind::PositionalOnly,
        ty,
        default: None,
    }
}

/// A positional-or-keyword parameter with a default.
pub const fn opt(name: &'static str, ty: Ty, default: Lit) -> Param {
    Param {
        name,
        kind: Kind::Positional,
        ty,
        default: Some(default),
    }
}

/// A keyword-only parameter with a default.
pub const fn kwonly(name: &'static str, ty: Ty, default: Lit) -> Param {
    Param {
        name,
        kind: Kind::KeywordOnly,
        ty,
        default: Some(default),
    }
}

/// A required keyword-only parameter (`def f(x, *, base)`).
pub const fn kwonly_required(name: &'static str, ty: Ty) -> Param {
    Param {
        name,
        kind: Kind::KeywordOnly,
        ty,
        default: None,
    }
}

/// `*name`.
pub const fn varargs(name: &'static str, ty: Ty) -> Param {
    Param {
        name,
        kind: Kind::VarArgs,
        ty,
        default: None,
    }
}

/// `**name`.
pub const fn varkw(name: &'static str) -> Param {
    Param {
        name,
        kind: Kind::VarKwargs,
        ty: Ty::Any,
        default: None,
    }
}

/// A kernel: the operation's semantics over bound arguments.
pub type Kernel = fn(&Ctx<'_>, &Args) -> Result<Value>;

/// Registers a module's operations in the table without editing the shared
/// list in `ops/mod.rs`: write `crate::register_ops! { NAME, OTHER, }` at
/// the start of a line in any module under `src/ops/`. The build script
/// collects every such module's `REGISTERED` slice, and `ops::TABLE`
/// appends them, in module-path order, after `ops::OPS`. The module only
/// needs its `mod` declaration (`pub mod` or `pub mod` when nested
/// below `ops`). Scaffolded by `just new-op`.
#[macro_export]
#[doc(hidden)]
macro_rules! register_ops {
    ($($op:path),* $(,)?) => {
        pub static REGISTERED: &[&$crate::op::Op] = &[$(&$op),*];
    };
}

/// A shortcut an adapter may take for an operation's commonest argument
/// shapes. It computes what the kernel computes, with the kernel's own
/// function, and the adapter falls back to the kernel for anything else
/// (any other argument kind, keywords, an error).
#[derive(Clone, Copy)]
pub enum Fast {
    /// Borrow a manual-rule snapshot and invoke the same shared rule evaluator
    /// (true) or recursive unknown-rule predicate (false).
    ManualRule(bool),
    /// Borrow two expression inputs for manual integration (false) or its
    /// owned rule tree (true), invoking the descriptor's shared entry kernel.
    ManualEntry(bool),
    /// Two borrowed expression records; invoke the same shared scalar kernel.
    ExprPair(fn(&bela_core::Context, &bela_core::Expr, &bela_core::Expr) -> Result<Value>),
    /// Decode expression storage and descriptor literal defaults, then invoke
    /// the same shared expression-slice kernel.
    Exprs(fn(&bela_core::Context, &[bela_core::Expr]) -> Result<Value>),
    /// A bound expression receiver with every optional argument omitted.
    /// Host-dependent decisions stay in the shared kernel, not its codec.
    DefaultReceiver(fn(&crate::Ctx<'_>, &bela_core::Expr) -> Result<Value>),
    /// Borrow polynomial and expression storage for the shared scalar kernel.
    PolyExpr(&'static (dyn std::any::Any + Send + Sync)),
    /// Decode primitive container records and invoke the same shared kernel.
    PrimitiveRecords(&'static (dyn std::any::Any + Send + Sync)),
    /// Borrow IntegralInfo's two expression fields and invoke the same
    /// engine rule selector, using literal defaults from the descriptor.
    ManualSelector,
    /// Borrow native sparse-series storage and call the same engine functions.
    Series(&'static (dyn std::any::Any + Send + Sync)),
    /// A variadic operation whose one-argument form returns that argument
    /// unchanged. The runtime can retain its identity without value decoding.
    SingleArgIdentity,
    /// FreeGroup.__new__ of the canonical class and None/an exact Symbol:
    /// read the runtime cache with the engine's tuple-hash calculation.
    FreeGroupSymbol,
    /// Canonical ideal module predicate; borrowed receiver, shared kernel.
    AgcaIdealZero,
    /// `K.add`/`sub`/`mul(a, b)`: SymPy's `a + b` (`a - b`, `a * b`),
    /// which an adapter whose host has the operator may apply directly
    /// (the kernel's [`Host::binary_operator`](crate::Host::binary_operator)).
    DomBinary(crate::Arith),
    /// `K.convert(a)` (no `base`) of a value already of `K`'s element
    /// type, or of an `int` for `ZZ`/`QQ`.
    DomConvert,
    /// `self.m(rule)` that is SymPy's `rule.get(self, self)`
    /// (`Atom.xreplace`): an adapter whose host has the mapping (Python's
    /// `dict`) may look the receiver up itself (the kernel's
    /// [`Host::mapping_get`](crate::Host::mapping_get)), returning the
    /// mapped object as it is.
    MappingGet,
    /// A borrowed polynomial helper on host containers and coefficients.
    /// The engine kernel uses the host's operators only on the supported
    /// operand shapes, falling back to the operation's general path.
    Dense(DenseFast),
    /// `e.as_coeff_add()` without dependencies (SymPy's `Expr`, `Add` and
    /// `Number` methods): an adapter whose host keeps the receiver's
    /// arguments may answer from them (`Add`'s rational first argument and
    /// the others), returning the host's own argument objects as SymPy's
    /// `self.args[1:]` does.
    CoeffAdd(CoeffAddKind),
    /// `conjuncts(e)` (`true`, `And.make_args`) or `disjuncts(e)` of an
    /// expression: an adapter that keeps an `And`'s `_argset` with its
    /// object may return it (SymPy returns the stored frozenset), and
    /// `frozenset((e,))` of another expression.
    MakeArgs(bool),
    /// Borrowed scalar input and primitive dictionary records; decisions
    /// come from the shared number-field utility, not the adapter.
    DiscriminantConstant,
    /// A `dpll` helper whose SymPy code is Python's set operations on the
    /// caller's sets: an adapter whose host has the sets may run it on
    /// them itself.
    Sets(SetFast),
    /// Owner metadata is decoded once by an adapter into its strongly typed
    /// plan. Legacy variants remain compatible until their family migrates.
    Owner(&'static OwnerFastPlan),
}

/// Immutable, cold-path fast metadata. Runtime does not name an owner's
/// mathematical argument types or invoke an erased mathematical callback.
pub struct OwnerFastPlan {
    pub key: &'static str,
    pub policy: &'static str,
    data: &'static (dyn std::any::Any + Send + Sync),
}
impl OwnerFastPlan {
    pub const fn new<T: Send + Sync + 'static>(
        key: &'static str,
        policy: &'static str,
        data: &'static T,
    ) -> Self {
        Self { key, policy, data }
    }
    /// Installation only: retain the resulting typed callback in the adapter.
    pub fn get<T: Send + Sync + 'static>(&self) -> Option<&'static T> {
        self.data.downcast_ref()
    }
}

/// The functions of [`Fast::Sets`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetFast {
    /// `unit_propagate_int_repr(clauses, s)` of a list or tuple of clauses.
    UnitPropagateIntRepr,
    /// `find_pure_symbol_int_repr(symbols, unknown_clauses)` of a list or
    /// tuple of clauses.
    FindPureSymbolIntRepr,
}

/// The classes of [`Fast::CoeffAdd`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoeffAddKind {
    /// `Expr.as_coeff_add()`: `(0, (self,))`.
    Expr,
    /// `Add.as_coeff_add()`: `(args[0], args[1:])` for a non-zero rational
    /// `args[0]`, else `(0, args)`.
    Add,
    /// `Number.as_coeff_add()`: `(self, ())` for a rational, else `(0,
    /// (self,))`.
    Number,
}

/// The borrowed polynomial functions of [`Fast::Dense`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DenseFast {
    /// `monomial_mul(A, B)` for exact tuples.
    MonomialMul,
    /// `monomial_lcm(A, B)` for exact tuples.
    MonomialLcm,
    /// `dup_LC(f, K)` of a non-empty list: `f[0]`.
    LC,
    /// `dup_TC(f, K)` of a non-empty list: `f[-1]`.
    TC,
    /// `dup_degree(f)`.
    DupDegree,
    /// `gf_degree(f)`, including -1 on the empty sequence.
    GfDegree,
    /// `sdm_LC(f, K)` of a non-empty sequence of terms: `f[0][1]`.
    SdmLC,
    /// `dmp_degree(f, u)`.
    DmpDegree,
    /// `dmp_strip(f, u)`.
    Strip,
    /// `dup_add(f, g, K)`.
    Add,
    /// `dup_sub(f, g, K)`.
    Sub,
    /// `dup_mul_ground(f, c, K)`.
    MulGround,
    /// `dup_eval(f, a, K)` over `ZZ` or `QQ` for a non-zero `a`.
    Eval,
    /// `gf_to_dict(f, p, symmetric=True)` (no `K`).
    GfToDict,
    /// `dmp_zero_p(f, u)` on borrowed nested lists.
    ZeroP,
    /// `dmp_zero(u)` using the host's list allocator.
    Zero,
    /// `dmp_ground(c, u)` using the host's list allocator.
    Ground,
    /// `dmp_ground_p(f, None, u)` on borrowed nested lists.
    GroundP,
    /// `dmp_ground_LC(f, u, K)` on non-empty nested lists.
    GroundLC,
    /// `dmp_ground_TC(f, u, K)` on non-empty nested lists.
    GroundTC,
}

/// An operation descriptor.
/// Owner-supplied binding diagnostics; runtime does not infer domain policy.
#[derive(Clone, Copy, Debug, Default)]
pub struct BindPolicy {
    pub diagnostic_name: Option<&'static str>,
}
pub type ForeignReceiver = fn(&Op, &Ctx<'_>, &Args) -> Option<Result<Value>>;

pub struct Op {
    /// Lexical adapters pass live closure cells; kernels control when to load them.
    pub cell_captures: bool,
    pub bind_policy: BindPolicy,
    /// Optional migration hint for surplus positional arguments.
    pub positional_overflow_hint: Option<&'static str>,
    /// Appended to a missing-argument error: how to supply what is missing
    /// (`log` explains `ln(x)` and `log(x, base=b)`).
    pub missing_argument_hint: Option<&'static str>,
    /// Convention-style string keywords, see [`crate::convention`].
    pub conventions: &'static [&'static crate::convention::Convention],
    pub foreign_receiver: Option<ForeignReceiver>,
    /// The adapters' name: SymPy's function name (`"limit"`), or
    /// `"Class.method"` for a method (`"Expr.series"`).
    pub name: &'static str,
    /// SymPy's home `module.qualname` (`"sympy.series.limits.limit"`):
    /// the docstring key, and the C alias.
    pub sympy: &'static str,
    /// Retained adapter wires can preserve source documentation (including
    /// an absent docstring) instead of using a SymPy doc lookup.
    pub source_doc: Option<Option<&'static str>>,
    /// For a method: the class it is installed on (the receiver is
    /// `params[0]`, named `self`).
    pub receiver: Option<&'static str>,
    /// A live record field shadows this operation on instances, not classes.
    pub instance_field: Option<&'static str>,
    /// A defining class whose retained runtime owns operand-free/static calls.
    /// This is a context lease, not a frozen module-global binding.
    pub runtime_class: Option<(&'static str, &'static str)>,
    pub params: &'static [Param],
    /// Source spelling of captured defaults held under private transport names.
    pub source_defaults: &'static [(&'static str, &'static str)],
    /// Source string annotations for introspection; never argument coercions.
    pub signature_annotations: &'static [(&'static str, &'static str)],
    /// Annotation names denote actual builtin objects, not forward-reference strings.
    pub signature_builtin_annotations: bool,
    /// A source decorator's published signature, independent of forwarding args.
    pub signature_override: Option<&'static str>,
    /// The result's type (documentation and C value kind).
    pub result: Ty,
    pub kernel: Kernel,
    /// An owner-defined program shared by native and runtime object execution.
    pub object_program: Option<&'static crate::object::program::Program>,
    /// The operation returns its only argument unchanged when it is
    /// already a SymPy object (`sympify(x) is x`): an adapter may answer
    /// such a call without binding it.
    pub identity_on_basic: bool,
    /// SymPy's method is `cacheit`: a repeated call gives the same result
    /// objects. The Python adapter keeps the result's new expression
    /// objects alive (the constructors' ring, emptied by `clear_cache()`),
    /// so a repeated call finds them instead of allocating new ones.
    pub cacheit: bool,
    /// With native arguments, this kernel needs no host services beyond
    /// NativeHost. Python may run it without the GIL; host objects still
    /// use the ordinary host path.
    pub detached: bool,
    /// A hash operation whose non-None integer cache is returned unchanged.
    /// Adapters may read this physical field without adopting an unpublished
    /// candidate, after proving default attribute lookup and this exact hash
    /// operation. The kernel still handles every uncached/overridden case.
    pub cached_hash_field: Option<&'static str>,
    /// Preserve host argument objects until the kernel requests their
    /// runtime protocols (including tuple identity and lazy iteration).
    /// Native arguments already have native kinds and need no change.
    pub borrow_objects: bool,
    /// An object-model getter returns its runtime object, not a value snapshot.
    pub retain_runtime_result: bool,
    /// Retain an existing thin Python transport frame for warning attribution.
    /// The transport must enter this kernel directly, not the public descriptor.
    pub source_frame: bool,
    /// A class method: the receiver (`params[0]`) is the class it is
    /// called on (`Matrix.eye(3)`); the Python adapter installs it as a
    /// `classmethod`. C passes any value for it.
    pub classmethod: bool,
    /// A static method: no receiver, every parameter is SymPy's own
    /// (`sin.taylor_term(n, x, *previous_terms)`); the Python adapter
    /// installs it as a `staticmethod`.
    pub staticmethod: bool,
    /// Inherited object binary-slot calling convention (positional-only).
    pub object_slot: bool,
    /// SymPy's object is a Python function that appears as another
    /// operation's default (`simplify(..., measure=count_ops)`), where its
    /// `repr` shows: the Python adapter makes it a function object
    /// (`<function count_ops>`), not a builtin.
    pub default_object: bool,
    /// A printing function of SymPy's `print_function(PrinterClass)`
    /// decorator: SymPy's qualified name of the printer class, whose
    /// settings (`_get_initial_settings()`) take the place of
    /// `**settings` in the function's signature.
    pub printer: Option<&'static str>,
    /// See [`Fast`].
    pub fast: Option<Fast>,
    /// A native constructor (a native function object such as `ln` or
    /// `arcsin`): the kernel runs under the native construction profile
    /// (`bela_core::build::memo::profile`).
    pub native_construction: bool,
    /// The binder's view of `params`, computed once: the number of leading
    /// positional parameters (including positional-only), and where `*args` and `**kwargs`
    /// are.
    pub shape: Shape,
}

/// See [`Op::shape`].
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub npos: usize,
    pub var_pos: Option<usize>,
    pub var_kw: Option<usize>,
}

impl Shape {
    const fn of(params: &[Param]) -> Shape {
        let mut npos = 0;
        while npos < params.len()
            && matches!(params[npos].kind, Kind::Positional | Kind::PositionalOnly)
        {
            npos += 1;
        }
        let (mut var_pos, mut var_kw) = (None, None);
        let mut i = 0;
        while i < params.len() {
            match params[i].kind {
                Kind::VarArgs if var_pos.is_none() => var_pos = Some(i),
                Kind::VarKwargs if var_kw.is_none() => var_kw = Some(i),
                _ => {}
            }
            i += 1;
        }
        Shape {
            npos,
            var_pos,
            var_kw,
        }
    }
}

impl Op {
    /// Explain how to migrate surplus positional arguments to the current signature.
    pub const fn positional_overflow_hint(mut self, hint: &'static str) -> Op {
        self.positional_overflow_hint = Some(hint);
        self
    }

    /// Explain how to supply a missing required argument.
    pub const fn missing_argument_hint(mut self, hint: &'static str) -> Op {
        self.missing_argument_hint = Some(hint);
        self
    }

    /// Declare convention-style string keywords (see [`crate::convention`]).
    pub const fn conventions(
        mut self,
        conventions: &'static [&'static crate::convention::Convention],
    ) -> Op {
        self.conventions = conventions;
        self
    }

    /// Internal instance protocols are deliberately unavailable on the class.
    /// A printer can then inspect the class without calling an unbound hook.
    pub fn is_instance_protocol(&self) -> bool {
        self.sympy
            .starts_with("sympy_bela._runtime.instance_protocol.")
    }

    pub const fn source_documentation(mut self, doc: Option<&'static str>) -> Self {
        self.source_doc = Some(doc);
        self
    }

    pub fn documentation(
        &self,
        lookup: impl FnOnce(&str) -> Option<&'static str>,
    ) -> Option<&'static str> {
        self.source_doc.unwrap_or_else(|| lookup(self.sympy))
    }

    pub const fn function(
        name: &'static str,
        sympy: &'static str,
        params: &'static [Param],
        result: Ty,
        kernel: Kernel,
    ) -> Op {
        Op {
            name,
            sympy,
            cell_captures: false,
            receiver: None,
            object_program: None,
            source_doc: None,
            bind_policy: BindPolicy {
                diagnostic_name: None,
            },
            positional_overflow_hint: None,
            missing_argument_hint: None,
            conventions: &[],
            foreign_receiver: None,
            signature_override: None,
            instance_field: None,
            runtime_class: None,
            params,
            source_defaults: &[],
            signature_annotations: &[],
            signature_builtin_annotations: false,
            result,
            kernel,
            identity_on_basic: false,
            cacheit: false,
            detached: false,
            cached_hash_field: None,
            borrow_objects: false,
            retain_runtime_result: false,
            source_frame: false,
            default_object: false,
            printer: None,
            fast: None,
            native_construction: false,
            shape: Shape::of(params),
            classmethod: false,
            staticmethod: false,
            object_slot: false,
        }
    }

    pub const fn method(
        name: &'static str,
        sympy: &'static str,
        receiver: &'static str,
        params: &'static [Param],
        result: Ty,
        kernel: Kernel,
    ) -> Op {
        Op {
            name,
            sympy,
            cell_captures: false,
            receiver: Some(receiver),
            object_program: None,
            source_doc: None,
            bind_policy: BindPolicy {
                diagnostic_name: None,
            },
            positional_overflow_hint: None,
            missing_argument_hint: None,
            conventions: &[],
            foreign_receiver: None,
            signature_override: None,
            instance_field: None,
            runtime_class: None,
            params,
            source_defaults: &[],
            signature_annotations: &[],
            signature_builtin_annotations: false,
            result,
            kernel,
            identity_on_basic: false,
            cacheit: false,
            detached: false,
            cached_hash_field: None,
            borrow_objects: false,
            retain_runtime_result: false,
            source_frame: false,
            default_object: false,
            printer: None,
            fast: None,
            native_construction: false,
            shape: Shape::of(params),
            classmethod: false,
            staticmethod: false,
            object_slot: false,
        }
    }

    /// Run the kernel under the native construction profile (see
    /// [`Op::native_construction`]).
    pub const fn native_construction(mut self) -> Op {
        self.native_construction = true;
        self
    }

    pub const fn cell_captures(mut self) -> Op {
        self.cell_captures = true;
        self
    }

    pub const fn bind_policy(mut self, policy: BindPolicy) -> Op {
        self.bind_policy = policy;
        self
    }

    pub const fn foreign_receiver(mut self, callback: ForeignReceiver) -> Op {
        self.foreign_receiver = Some(callback);
        self
    }

    /// Allow native-argument execution without the Python GIL.
    pub const fn cached_hash(mut self, field: &'static str) -> Op {
        self.cached_hash_field = Some(field);
        self
    }

    pub const fn detached(mut self) -> Op {
        self.detached = true;
        self
    }

    /// Declare that the operation returns its only argument unchanged
    /// when it is already a SymPy object (see [`Op::identity_on_basic`]).
    pub const fn identity_on_basic(mut self) -> Op {
        self.identity_on_basic = true;
        self
    }

    /// Declare [`Op::cacheit`].
    pub const fn cacheit(mut self) -> Op {
        self.cacheit = true;
        self
    }

    /// Preserve the declaring class method while exposing its instance field.
    pub const fn instance_field(mut self, field: Option<&'static str>) -> Op {
        self.instance_field = field;
        self
    }

    /// Retain the defining runtime even when no operand supplies its lease.
    /// Module globals are still resolved live by the kernel on that runtime.
    pub const fn runtime_class(mut self, module: &'static str, name: &'static str) -> Op {
        self.runtime_class = Some((module, name));
        self
    }

    /// Preserve source string annotations independently of binding types.
    pub const fn annotations(mut self, annotations: &'static [(&'static str, &'static str)]) -> Op {
        self.signature_annotations = annotations;
        self
    }

    /// Resolve annotation names to builtin objects (e.g. the type `bool`)
    /// or qualified runtime classes (canonical `sympy.*` module names).
    /// This is introspection metadata only, never argument coercion.
    pub const fn builtin_annotations(mut self) -> Op {
        self.signature_builtin_annotations = true;
        self
    }

    /// Preserve the actual object returned by a hosted object-model getter.
    pub const fn retain_runtime_result(mut self) -> Op {
        self.retain_runtime_result = true;
        self
    }

    /// Preserve host argument identity and defer reading its protocols.
    pub const fn with_object_program(
        mut self,
        program: &'static crate::object::program::Program,
    ) -> Self {
        self.object_program = Some(program);
        self
    }

    /// Retain the source transport frame for warning attribution.
    pub const fn source_frame(mut self) -> Op {
        self.source_frame = true;
        self.borrow_objects = true;
        self
    }

    pub const fn borrow_objects(mut self) -> Op {
        self.borrow_objects = true;
        self
    }

    /// Preserve source default spelling without replacing its captured object.
    pub const fn source_defaults(
        mut self,
        defaults: &'static [(&'static str, &'static str)],
    ) -> Op {
        self.source_defaults = defaults;
        self
    }

    /// Declare [`Op::default_object`].
    pub const fn default_object(mut self) -> Op {
        self.default_object = true;
        self
    }

    /// Declare a printing function of printer class `printer` (see
    /// [`Op::printer`]).
    pub const fn print_function(mut self, printer: &'static str) -> Op {
        self.printer = Some(printer);
        self
    }

    /// Declare an adapter shortcut (see [`Fast`]).
    pub const fn fast(mut self, fast: Fast) -> Op {
        self.fast = Some(fast);
        self
    }

    /// Declare a class method (see [`Op::classmethod`]).
    pub const fn classmethod(mut self) -> Op {
        self.classmethod = true;
        self
    }

    /// Declare a static method (see [`Op::staticmethod`]).
    pub const fn staticmethod(mut self) -> Op {
        self.staticmethod = true;
        self
    }

    /// The same method installed on another class under SymPy's name
    /// there (SymPy's deprecated matrix mixins define the methods
    /// `MatrixBase` now has).
    pub const fn alias(
        base: &'static Op,
        name: &'static str,
        sympy: &'static str,
        receiver: &'static str,
    ) -> Op {
        Op {
            name,
            sympy,
            cell_captures: base.cell_captures,
            receiver: Some(receiver),
            bind_policy: BindPolicy {
                diagnostic_name: None,
            },
            positional_overflow_hint: base.positional_overflow_hint,
            missing_argument_hint: base.missing_argument_hint,
            conventions: base.conventions,
            foreign_receiver: None,
            source_doc: base.source_doc,
            instance_field: base.instance_field,
            runtime_class: base.runtime_class,
            params: base.params,
            source_defaults: base.source_defaults,
            signature_annotations: base.signature_annotations,
            signature_builtin_annotations: base.signature_builtin_annotations,
            signature_override: base.signature_override,
            result: base.result,
            kernel: base.kernel,
            object_program: base.object_program,
            identity_on_basic: base.identity_on_basic,
            cacheit: base.cacheit,
            detached: base.detached,
            // A different owner must explicitly promise its cached-hash path.
            cached_hash_field: None,
            borrow_objects: base.borrow_objects,
            retain_runtime_result: base.retain_runtime_result,
            source_frame: base.source_frame,
            default_object: base.default_object,
            printer: base.printer,
            fast: base.fast,
            native_construction: base.native_construction,
            shape: base.shape,
            classmethod: base.classmethod,
            staticmethod: base.staticmethod,
            object_slot: base.object_slot,
        }
    }

    /// A compatibility function name sharing the canonical operation's
    /// signature, kernel, defaults and runtime-protocol flags.
    pub const fn function_alias(base: &'static Op, name: &'static str, sympy: &'static str) -> Op {
        let mut alias = Self::alias(base, name, sympy, "");
        alias.receiver = None;
        alias
    }

    /// A decorator's signature, without changing its argument forwarding.
    pub const fn published_signature(mut self, signature: &'static str) -> Self {
        self.signature_override = Some(signature);
        self
    }

    /// The bare name of a qualified method.
    pub fn short_name(&self) -> &'static str {
        self.name.rsplit('.').next().unwrap_or(self.name)
    }

    /// The parameter index of `name`.
    pub fn index(&self, name: &str) -> Option<usize> {
        self.params.iter().position(|p| p.name == name)
    }

    /// Use the inherited object's binary-slot arity and keyword diagnostics.
    pub const fn object_slot(mut self) -> Self {
        self.object_slot = true;
        self
    }

    /// Shared signature text, including receivers and positional-only `/`.
    /// Annotated operations use an inspect.Signature in the Python adapter:
    /// CPython's builtin text-signature parser cannot express annotations.
    pub fn text_signature(&self) -> String {
        if let Some(signature) = self.signature_override {
            return signature.into();
        }
        let mut parts = Vec::with_capacity(self.params.len());
        let mut star = false;
        for (i, p) in self.params.iter().enumerate() {
            let mut s = String::new();
            match p.kind {
                Kind::VarArgs => {
                    star = true;
                    s.push('*');
                }
                Kind::VarKwargs => s.push_str("**"),
                Kind::KeywordOnly if !star => {
                    star = true;
                    parts.push("*".to_string());
                }
                _ => {}
            }
            if i == 0
                && self.receiver.is_some()
                && !self.staticmethod
                && !matches!(p.kind, Kind::VarArgs | Kind::VarKwargs)
            {
                s.push('$');
            }
            s.push_str(p.name);
            let annotation = self
                .signature_annotations
                .iter()
                .find(|(name, _)| *name == p.name);
            if let Some((_, annotation)) = annotation {
                s.push_str(": ");
                if self.signature_builtin_annotations {
                    s.push_str(annotation);
                } else {
                    s.push_str(
                        &Value::str(annotation)
                            .py_repr()
                            .expect("literal string repr"),
                    );
                }
            }
            if let Some(d) = p.default {
                s.push_str(if annotation.is_some() { " = " } else { "=" });
                if let Some((_, spelling)) = self
                    .source_defaults
                    .iter()
                    .find(|(name, _)| *name == p.name)
                {
                    s.push_str(spelling);
                } else {
                    s.push_str(&d.repr());
                }
            }
            parts.push(s);
            if p.kind == Kind::PositionalOnly
                && self
                    .params
                    .get(i + 1)
                    .is_none_or(|next| next.kind != Kind::PositionalOnly)
            {
                parts.push("/".into());
            }
        }
        let mut signature = format!("({})", parts.join(", "));
        if let Some((_, annotation)) = self
            .signature_annotations
            .iter()
            .find(|(name, _)| *name == "return")
        {
            signature.push_str(" -> ");
            if self.signature_builtin_annotations {
                signature.push_str(annotation);
            } else {
                signature.push_str(
                    &Value::str(annotation)
                        .py_repr()
                        .expect("literal string repr"),
                );
            }
        }
        signature
    }

    /// Run the operation on bound arguments.
    pub fn run(&self, ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
        if crate::bind::floats::is_native(self) {
            crate::bind::floats::check(self, args, ctx.host)?;
        }
        // C's nominal class-name codec must be resolved before a Hosted
        // argument transfers execution to its runtime. A Python string passed
        // to an unbound __func__ remains a string (its host already exports).
        let class_args = if !ctx.host.exports_containers()
            && (self.classmethod
                || (self.staticmethod && self.params.first().is_some_and(|p| p.name == "cls")))
            && let Value::Str(name) = args.value(0)
            && let Some(spec) =
                crate::object::class::all().find(|spec| spec.name == &*name || spec.key == &*name)
        {
            Some(args.with_receiver(Value::Class(spec.key.into())))
        } else {
            None
        };
        let class_args = class_args.or_else(|| {
            if !ctx.host.exports_containers()
                && (self.classmethod
                    || (self.staticmethod && self.params.first().is_some_and(|p| p.name == "cls")))
                && let Value::ClassIdentity(class) = args.value(0)
                && class.original().is_none()
                && let Ok(info) = class.info()
            {
                Some(args.with_receiver(Value::Class(
                    format!("{}.{}", info.module, info.name).into(),
                )))
            } else {
                None
            }
        });
        let runtime_args = class_args.as_ref().unwrap_or(args);
        // A Hosted argument owns the runtime for the whole operation, not
        // just individual attribute reads (A4.3). This includes constructors
        // and classmethods such as DomainMatrix.from_rep(cls, hosted_ddm).
        if !ctx.host.exports_containers() {
            let values = (0..self.params.len())
                .map(|index| args.value(index))
                .chain(args.varargs.iter().cloned())
                .chain(args.varkw.iter().map(|(_, value)| value.clone()));
            for value in values {
                if let Value::ClassIdentity(class) = &value
                    && let Some(result) = class.run_bound_operation(self, runtime_args)?
                {
                    return Ok(result);
                }
                if let Some(state) = crate::object::instance::of(&value)
                    && let Some(view) = crate::object::instance::view(&state)?
                    && let Some(result) = view.run_bound_operation(self, runtime_args)?
                {
                    return Ok(result);
                }
            }
        }
        // A retained runtime class owns static/class operations too. In
        // particular Basic.__new__ must perform the caller subclass's writes.
        if !ctx.host.exports_containers()
            && self.receiver.is_some()
            && (self.classmethod || self.staticmethod)
            && !self.params.is_empty()
            && let Value::ClassIdentity(class) = args.value(0)
            && let Some(value) = class.run_bound_operation(self, args)?
        {
            return Ok(value);
        }
        if !ctx.host.exports_containers()
            && let Some((module, name)) = self.runtime_class
            && crate::object::defaults::is_captured(module, name)
            && let Value::ClassIdentity(class) = crate::object::defaults::captured(module, name)
            && let Some(value) = class.run_bound_operation(self, args)?
        {
            return Ok(value);
        }
        // A class-named method on an object of another class runs that
        // class's body, as SymPy's unbound methods do.
        if self.receiver.is_some()
            && !self.classmethod
            && !self.staticmethod
            && !self.params.is_empty()
            && let Some(callback) = self.foreign_receiver
            && let Some(result) = callback(self, ctx, args)
        {
            return result;
        }
        let _profile = self
            .native_construction
            .then(bela_core::build::memo::profile::native);
        (self.kernel)(ctx, args)
    }
}

impl std::fmt::Debug for Op {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.name, self.text_signature())
    }
}

#[cfg(test)]
#[path = "op/literal_signature_tests.rs"]
mod literal_signature_tests;

#[cfg(test)]
#[path = "op/native_construction_tests.rs"]
mod native_construction_tests;
