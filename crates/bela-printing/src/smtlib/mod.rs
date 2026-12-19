//! SymPy's `SMTLibPrinter` and `smtlib_code`: expressions as SMT-LIB
//! S-expressions, with declarations for their symbols and functions and
//! assertions for their Boolean parts.
//!
//! SymPy's printer is driven by Python values: the symbol table maps
//! symbols and function classes to Python types (`bool`, `int`, `float`,
//! `Callable[[...], ...]`), and `known_types` / `known_functions` map
//! Python types and classes to SMT names. Here those are [`TypeKey`]s,
//! [`SymVal`]s and [`Key`]s; the bindings turn Python values into them
//! (and back) and give the objects Rust can't name an index of their own.
//!
//! - [`printer`]: `SMTLibPrinter`'s methods; `numbers`: those for
//!   numbers.
//! - [`code`]: `smtlib_code` (fallback types, declarations, assertions).
//! - [`infer`]: type inference (`_auto_infer_smtlib_types`).
//!
//! The output follows SymPy 1.14's `sympy/printing/smtlib.py` character
//! for character. Copyright (c) SymPy Development Team, BSD-3-Clause (the
//! printing rules).

pub mod code;
pub mod infer;
mod numbers;
pub mod printer;

#[cfg(test)]
mod tests;

use crate::expr::{Compound, Context, Expr, Node};
use crate::function::FunctionHead;
use crate::predicate::{self as pred, Pred};

pub use code::{Item, SmtHost, SmtOptions, smtlib_code};
pub use infer::infer_types;
pub use printer::SmtlibPrinter;

/// A Python type, as a key of `known_types` or an element of a
/// `Callable`'s `__args__`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TypeKey {
    Bool,
    Int,
    Float,
    /// Any other object, by the bindings' index for it.
    Other(usize),
}

/// What a symbol table value is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SymKind {
    /// A type (`isinstance(v, type)`).
    Type(TypeKey),
    /// A `typing.Callable[[params], result]`: its `__args__`.
    Callable(Vec<TypeKey>),
    /// Anything else.
    Other,
}

/// A symbol table value. `id` is the bindings' index of the Python
/// object (None for `bool`, `int` and `float`); equal objects have equal
/// ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymVal {
    pub kind: SymKind,
    pub id: Option<usize>,
}

impl SymVal {
    /// The builtin type `t`.
    pub fn of(t: TypeKey) -> SymVal {
        SymVal {
            kind: SymKind::Type(t),
            id: None,
        }
    }

    /// `v.__args__`, if it has them.
    pub fn args(&self) -> Option<&[TypeKey]> {
        match &self.kind {
            SymKind::Callable(a) => Some(a),
            _ => None,
        }
    }

    /// Whether this is the type `t` (`v == t`).
    pub fn is(&self, t: &TypeKey) -> bool {
        matches!(&self.kind, SymKind::Type(k) if k == t)
    }
}

/// A class, as a key of `known_functions` or the symbol table.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClassKey {
    /// A class by its name (`Add`, `sin`, ...).
    Named(String),
    /// A `Function` class (`Function('f')` or a subclass).
    Head(FunctionHead),
}

/// A key of the symbol table or of `known_functions`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// An instance (a symbol, a predicate such as `Q.eq`, ...).
    Expr(Expr),
    /// A class (`type(e)`).
    Class(ClassKey),
    /// Any other object, by the bindings' index for it.
    Other(usize),
}

impl Key {
    /// The key of the class named `name`.
    pub fn named(name: &str) -> Key {
        Key::Class(ClassKey::Named(name.to_string()))
    }
}

/// `{key: value}`, as a Python dict keeps it: in insertion order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table<K, V>(pub Vec<(K, V)>);

impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Table(Vec::new())
    }
}

impl<K: PartialEq, V> Table<K, V> {
    pub fn get(&self, k: &K) -> Option<&V> {
        self.0.iter().find(|(x, _)| x == k).map(|(_, v)| v)
    }

    pub fn contains(&self, k: &K) -> bool {
        self.get(k).is_some()
    }

    /// `d[k] = v`.
    pub fn insert(&mut self, k: K, v: V) {
        match self.0.iter_mut().find(|(x, _)| *x == k) {
            Some(slot) => slot.1 = v,
            None => self.0.push((k, v)),
        }
    }
}

/// The symbol table: symbols and function classes to their types.
pub type SymbolTable = Table<Key, SymVal>;

/// The printer's settings (`precision`, `known_types`, `known_constants`,
/// `known_functions`).
#[derive(Clone, Debug)]
pub struct SmtlibSettings {
    pub precision: Option<i64>,
    pub known_types: Table<TypeKey, String>,
    pub known_constants: Table<Expr, String>,
    pub known_functions: Table<Key, String>,
}

/// The classes of `SMTLibPrinter._default_settings['known_functions']`,
/// with their SMT names, in order; the predicates are in
/// [`DEFAULT_PREDICATES`], after the relationals.
pub const DEFAULT_FUNCTIONS: &[(&str, &str)] = &[
    ("Add", "+"),
    ("Mul", "*"),
    ("Equality", "="),
    ("LessThan", "<="),
    ("GreaterThan", ">="),
    ("StrictLessThan", "<"),
    ("StrictGreaterThan", ">"),
    ("exp", "exp"),
    ("log", "log"),
    ("Abs", "abs"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("asin", "arcsin"),
    ("acos", "arccos"),
    ("atan", "arctan"),
    ("atan2", "arctan2"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("Min", "min"),
    ("Max", "max"),
    ("Pow", "pow"),
    ("And", "and"),
    ("Or", "or"),
    ("Xor", "xor"),
    ("Not", "not"),
    ("ITE", "ite"),
    ("Implies", "=>"),
];

/// The predicates of the default `known_functions` (`EqualityPredicate()`,
/// ...), with their SMT names.
pub const DEFAULT_PREDICATES: &[(Pred, &str)] = &[
    (Pred::Eq, "="),
    (Pred::Le, "<="),
    (Pred::Ge, ">="),
    (Pred::Lt, "<"),
    (Pred::Gt, ">"),
];

/// `known_types`' default: `{bool: 'Bool', int: 'Int', float: 'Real'}`.
pub fn default_known_types() -> Table<TypeKey, String> {
    Table(vec![
        (TypeKey::Bool, "Bool".into()),
        (TypeKey::Int, "Int".into()),
        (TypeKey::Float, "Real".into()),
    ])
}

/// `known_functions`' default, in SymPy's order.
pub fn default_known_functions(ctx: &Context) -> Table<Key, String> {
    let mut t: Vec<(Key, String)> = Vec::new();
    for (i, (name, op)) in DEFAULT_FUNCTIONS.iter().enumerate() {
        t.push((Key::named(name), op.to_string()));
        if i == 6 {
            for (p, op) in DEFAULT_PREDICATES {
                t.push((Key::Expr(ctx.predicate(*p)), op.to_string()));
            }
        }
    }
    Table(t)
}

impl SmtlibSettings {
    /// `SMTLibPrinter._default_settings`.
    pub fn new(ctx: &Context) -> SmtlibSettings {
        SmtlibSettings {
            precision: None,
            known_types: default_known_types(),
            known_constants: Table::default(),
            known_functions: default_known_functions(ctx),
        }
    }
}

/// An error SymPy's printer and `smtlib_code` raise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmtError {
    /// `KeyError(key)` from `known_functions` or the symbol table.
    Key(Key),
    /// `KeyError(type)` from `known_types`.
    KeyType(TypeKey),
    ValueError(String),
    TypeError(String),
    /// `TypeError` from type inference: `sym` is both `old` and `new`.
    Conflict {
        sym: Expr,
        old: SymVal,
        new: SymVal,
    },
    AssertionError,
    /// `emptyPrinter`'s `NotImplementedError` for an expression.
    NotImplemented(Expr),
    /// A value without `__args__` was used as a `Callable`.
    NoArgs(SymVal),
    /// `IndexError` (an empty `Callable`'s `__args__[-1]`).
    IndexError,
    RecursionError,
    /// A Python callback raised (the bindings hold the exception).
    Host,
}

pub type SmtResult<T> = Result<T, SmtError>;

/// `_is_legal_name(s)`.
pub fn is_legal_name(s: &str) -> bool {
    match s.chars().next() {
        None => false,
        Some(c) if c.is_numeric() => false,
        _ => s.chars().all(|c| c.is_alphanumeric() || c == '_'),
    }
}

/// The SymPy classes of `e`, most specific first (`_print` looks for
/// `_print_<Class>` under these names).
pub fn classes(e: &Expr) -> Vec<&'static str> {
    let mut mro = super::mro::mro(e);
    if let Node::Compound(k @ Compound::AppliedPredicate, a) = e.node()
        && pred::class_name(*k, a) == "AppliedBinaryRelation"
    {
        mro.insert(0, "AppliedBinaryRelation");
    }
    mro
}

/// `type(e)`, as a key.
pub fn class_key(e: &Expr) -> Key {
    match e.node() {
        Node::Apply(h, _) => Key::Class(ClassKey::Head(h.clone())),
        _ => Key::named(classes(e)[0]),
    }
}

/// Whether `e` is an instance of the class `name`.
pub fn is_a(e: &Expr, name: &str) -> bool {
    classes(e).contains(&name)
}

/// SymPy's `e.is_Function` (`Application` instances).
pub fn is_function(e: &Expr) -> bool {
    is_a(e, "Application")
}

/// SymPy's `e.is_Boolean` (Boolean atoms and functions).
pub fn is_boolean_attr(e: &Expr) -> bool {
    let c = classes(e);
    c.contains(&"BooleanAtom") || c.contains(&"BooleanFunction")
}

/// Whether `e` is an undefined function application (`f(x)`).
pub fn undefined_head(e: &Expr) -> Option<&FunctionHead> {
    match e.node() {
        Node::Apply(h, _) if h.is_undefined() => Some(h),
        _ => None,
    }
}
