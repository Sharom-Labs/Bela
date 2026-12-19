//! Attribute and method lookup on engine values that are not object-model
//! instances (contract A6.4): expressions, `Poly`, domains and domain
//! elements, as a native caller (C, a kernel without a runtime) reads them.
//!
//! `getattr(v, name)` walks the value's SymPy class MRO (`mro`). At the
//! first class that defines `name` in the shared table, a table method
//! (`Class.name`, receiver `Class`) comes back bound to `v`, and a
//! registered value attribute ([`ValueAttrs`], SymPy's properties and
//! class attributes) is read. SymPy's class flags (`is_Add`, `is_Symbol`)
//! follow the MRO. A new attribute is a table method or a `ValueAttrs`
//! entry, never a host arm. With a runtime the runtime's own `getattr`
//! answers instead.
use crate::{Ctx, Op, Result, Value};

/// Value attributes of a SymPy class (properties and class attributes
/// that are not table methods): registered with `register_value_attrs!`
/// in any `src/ops/` module, as classes are.
pub struct ValueAttrs {
    /// The SymPy class name, as the MRO lists it (`"Basic"`, `"Domain"`).
    pub class: &'static str,
    pub attrs: &'static [(&'static str, fn(&Ctx<'_>, &Value) -> Result<Value>)],
}

/// Registers [`ValueAttrs`], as `register_classes!` does classes.
#[macro_export]
#[doc(hidden)]
macro_rules! register_value_attrs {
    ($($attrs:path),* $(,)?) => {
        pub static REGISTERED_VALUE_ATTRS: &[&$crate::object::value::ValueAttrs] =
            &[$(&$attrs),*];
    };
}

fn groups() -> impl Iterator<Item = &'static ValueAttrs> {
    super::class::value_attr_groups()
        .iter()
        .flat_map(|g| g.iter().copied())
        .chain(BUILTIN.iter())
        .chain(builtin_owner_attrs())
}

/// The SymPy class names of `v`, most specific first (empty when the
/// value has no SymPy class here).
pub fn mro(v: &Value) -> Vec<&'static str> {
    if let Some(mro) = crate::payload::nominal_mro(v) {
        return mro;
    }
    match v {
        Value::Payload(payload) => {
            let spec = payload.descriptor().spec();
            if let Some(mro) = spec.legacy_mro {
                return mro(payload);
            }
            (spec.protocols.class)(payload).map_or_else(Vec::new, |class| {
                super::class::mro(class).map(|class| class.name).collect()
            })
        }
        Value::Expr(e) => {
            if let Some(class) = crate::registry::expression_routes(e)
                .iter()
                .find_map(|route| (route.protocols.class)(e))
            {
                return super::class::mro(class).map(|class| class.name).collect();
            }
            let mut classes = (crate::runtime_services::class_metadata().mro)(e);
            // The printer's MRO names no `Wild` (it prints as a Symbol).
            if let bela_core::Node::Symbol(s) = e.node()
                && s.is_wild()
                && let Some(i) = classes.iter().position(|c| *c == "Symbol")
            {
                classes.insert(i, "Wild");
            }
            classes
        }
        Value::Bool(_) => vec!["bool", "int", "object"],

        // Immutable sparse-ring definitions expose their mathematical mixin
        // methods through the same value metadata as other engine leaves.

        // An element's own class (`PythonMPQ`, `int`) is not named here;
        // its numeric attributes are `DomainElement`'s.
        // Algebraic-domain coefficients and standalone ANP values name the
        // same immutable mathematical class (and expose the same methods).

        // Intrinsic shared leaves already carry a nominal class tag. Their
        // table methods use the same registry as immutable engine values;
        // object-model instances are handled before this metadata fallback.
        // Immutable mathematical matrix leaves publish the same nominal
        // metadata as their general object owners (not a second mutable store).
        Value::Shared(object) => vec![object.kind()],

        _ => Vec::new(),
    }
}

/// What `name` is on the first class of `v`'s MRO defining it.
enum Found {
    Method(&'static Op),
    Attr(fn(&Ctx<'_>, &Value) -> Result<Value>),
}

fn find(v: &Value, name: &str) -> Option<Found> {
    for class in mro(v) {
        if let Some(op) = crate::ops::methods_of(class).find(|op| op.short_name() == name) {
            return Some(Found::Method(op));
        }
        if let Some((_, get)) = groups()
            .filter(|g| g.class == class)
            .flat_map(|g| g.attrs.iter())
            .find(|(n, _)| *n == name)
        {
            return Some(Found::Attr(*get));
        }
    }
    None
}

/// SymPy's class flags and the classes that set them.
const FLAGS: &[(&str, &[&str])] = &[
    ("is_Add", &["Add"]),
    ("is_AlgebraicNumber", &["AlgebraicNumber"]),
    ("is_Atom", &["Atom"]),
    ("is_Derivative", &["Derivative"]),
    ("is_Dummy", &["Dummy"]),
    ("is_Equality", &["Equality"]),
    ("is_Float", &["Float"]),
    ("is_Function", &["Function", "Application"]),
    ("is_Indexed", &["Indexed"]),
    ("is_Integer", &["Integer"]),
    ("is_MatAdd", &["MatAdd"]),
    ("is_MatMul", &["MatMul"]),
    ("is_Matrix", &["MatrixExpr", "MatrixBase"]),
    ("is_Mul", &["Mul"]),
    ("is_Not", &["Not"]),
    ("is_Number", &["Number"]),
    ("is_NumberSymbol", &["NumberSymbol"]),
    ("is_Order", &["Order"]),
    ("is_Piecewise", &["Piecewise"]),
    ("is_Point", &["Point"]),
    ("is_Poly", &["Poly"]),
    ("is_Pow", &["Pow"]),
    ("is_Rational", &["Rational"]),
    ("is_Relational", &["Relational"]),
    ("is_Symbol", &["Symbol"]),
    (
        "is_symbol",
        &["Symbol", "IndexedBase", "Indexed", "MatrixSymbol"],
    ),
    ("is_Vector", &["Vector"]),
    ("is_Wild", &["Wild"]),
];

/// `getattr(v, name)` natively, None when the value's classes do not
/// define `name` here (the caller raises its `AttributeError`).
pub fn attribute(c: &Ctx<'_>, v: &Value, name: &str) -> Result<Option<Value>> {
    if let Some(result) = crate::payload::get_attr(c, v, name)
        && let crate::payload::Attempt::Handled(value) = result?
    {
        return Ok(Some(value));
    }
    if let Value::Class(class) = v
        && let Some(op) = crate::ops::methods_of(class)
            .find(|op| op.short_name() == name && (op.classmethod || op.staticmethod))
    {
        return Ok(Some(super::callable::bound(v.clone(), op)));
    }

    if let Some(found) = builtin_metadata(v, name) {
        return Ok(Some(found));
    }
    match find(v, name) {
        Some(Found::Method(op)) => {
            return Ok(Some(if op.staticmethod {
                Value::Builtin(op.name)
            } else if op.classmethod {
                let name = mro(v)
                    .first()
                    .copied()
                    .unwrap_or_else(|| op.receiver.unwrap());
                let class = super::class::all()
                    .find(|spec| spec.name == name)
                    .map(|spec| Value::ClassIdentity(spec.identity()))
                    .unwrap_or_else(|| Value::Class(name.into()));
                super::callable::bound(class, op)
            } else {
                super::callable::bound(v.clone(), op)
            }));
        }
        Some(Found::Attr(get)) => return get(c, v).map(Some),
        None => {}
    }
    if matches!(v, Value::Shared(_)) {
        for get in late_owner_attrs() {
            if let Some(value) = (get.0)(c, v, name)? {
                return Ok(Some(value));
            }
        }
    }
    let classes = mro(v);
    if classes.contains(&"Basic")
        && let Some((_, setters)) = FLAGS.iter().find(|(flag, _)| *flag == name)
    {
        return Ok(Some(Value::Bool(
            setters.iter().any(|s| classes.contains(s)),
        )));
    }
    Ok(None)
}

/// The builtin classes a primitive value's `__class__` names natively (as
/// `Value::Builtin`, the form `defaultdict(int)` factories take).
const BUILTIN_CLASSES: &[&str] = &[
    "NoneType",
    "NotImplementedType",
    "bool",
    "int",
    "float",
    "str",
    "bytes",
    "list",
    "tuple",
    "dict",
    "set",
    "frozenset",
    "slice",
];

/// Class metadata of primitive values (object-L, G3 residue:
/// `ActuatorBase.__repr__(42)`, a dataclass `__eq__(42)` reading
/// `other.__class__`): `v.__class__` of a primitive is its builtin class,
/// whose `__name__`/`__qualname__` is the type name and `__module__`
/// `builtins`.
fn builtin_metadata(v: &Value, name: &str) -> Option<Value> {
    match (v, name) {
        (Value::Builtin(class), "__name__" | "__qualname__") if BUILTIN_CLASSES.contains(class) => {
            Some(Value::str(class))
        }
        (Value::Builtin(class), "__module__") if BUILTIN_CLASSES.contains(class) => {
            Some(Value::str("builtins"))
        }
        (Value::Builtin(class), "__class__") if BUILTIN_CLASSES.contains(class) => {
            Some(Value::Builtin("type"))
        }
        // A function class's own metadata (`sin.__module__`).
        (Value::Function(f), "__name__" | "__qualname__") => Some(Value::str(f.name())),
        (Value::Function(f), "__module__") => {
            let shown = (crate::runtime_services::class_metadata().class_repr)(f.name(), false);
            let module = shown
                .strip_prefix("<class '")?
                .strip_suffix("'>")?
                .rsplit_once('.')?
                .0
                .to_string();
            Some(Value::str(&module))
        }
        // `f(t).func`, `sin(x).func`: the function class (object-M, lane
        // A's G3 residue), what the source's printers and `func(*args)`
        // rebuilds read.
        (Value::Expr(e), "func") => match e.node() {
            bela_core::Node::Func(f, _) => {
                Some(Value::Function(bela_core::raw::FunctionRef::Builtin(*f)))
            }
            bela_core::Node::Apply(h, _) => Some(Value::Function(
                bela_core::raw::FunctionRef::Head(h.clone()),
            )),
            _ => None,
        },
        (Value::Expr(_), "__class__") => mro(v).first().map(|name| Value::Class((*name).into())),

        (_, "__class__") => {
            let class = v.builtin_type_name()?;
            BUILTIN_CLASSES
                .iter()
                .find(|c| **c == class)
                .map(|c| Value::Builtin(c))
        }
        _ => None,
    }
}

/// `v.name(*args, **kwargs)` natively for a table method of `v`'s class,
/// None when its classes have no such method here.
pub fn call(
    c: &Ctx<'_>,
    v: &Value,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Option<Value>> {
    match find(v, name) {
        Some(Found::Method(op)) => {
            let positional = if op.staticmethod {
                args
            } else {
                std::iter::once(v.clone()).chain(args).collect()
            };
            let bound = crate::bind(
                op,
                positional,
                kwargs.iter().map(|(k, x)| (k.as_str(), x.clone())),
            )?;
            op.run(c, &bound).map(Some)
        }
        Some(Found::Attr(get)) => {
            let f = get(c, v)?;
            c.host.call_kw(&f, args, kwargs).map(Some)
        }
        None => Ok(None),
    }
}

/// `Basic.free_symbols`: a set of the expression's free symbols.
fn free_symbols(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let Value::Expr(e) = v else {
        return Err(bela_core::Error::Type("free_symbols of a non-expression".into()).into());
    };
    let symbols = c
        .core
        .free_symbols(e)
        .into_iter()
        .map(Value::Expr)
        .collect();
    let s = super::set::from_items(c, super::set::Flavor::Set, symbols)?;
    Ok(Value::Shared(s.object()))
}

/// `Basic.args`: the expression's arguments.
fn args(_: &Ctx<'_>, v: &Value) -> Result<Value> {
    let Value::Expr(e) = v else {
        return Err(bela_core::Error::Type("args of a non-expression".into()).into());
    };
    Ok(Value::Tuple(
        bela_core::order::sympy_args(e)
            .iter()
            .cloned()
            .map(Value::Expr)
            .collect(),
    ))
}

/// The attributes registered here (the rest live beside their kernels).
static BUILTIN: &[ValueAttrs] = &[ValueAttrs {
    class: "Basic",
    attrs: &[
        ("free_symbols", free_symbols),
        ("args", args),
        ("func", |c, v| c.host.class_of(v)),
    ],
}];

/// The late owner fallback may read attributes, but must not bind a method
/// to a reconstructed leaf instead of its original retained receiver.
pub fn attribute_getter(v: &Value, name: &str) -> Option<fn(&Ctx<'_>, &Value) -> Result<Value>> {
    match find(v, name) {
        Some(Found::Attr(get)) => Some(get),
        _ => None,
    }
}

/// Legacy builtin attributes retain their slot after registered attributes.
pub struct BuiltinAttrs(pub &'static [ValueAttrs]);
pub struct LateAttrs(pub fn(&Ctx<'_>, &Value, &str) -> Result<Option<Value>>);
fn builtin_owner_attrs() -> impl Iterator<Item = &'static ValueAttrs> {
    static OWNERS: std::sync::OnceLock<Vec<&'static BuiltinAttrs>> = std::sync::OnceLock::new();
    OWNERS
        .get_or_init(|| crate::registry::services::<BuiltinAttrs>().collect())
        .iter()
        .flat_map(|owner| owner.0.iter())
}
fn late_owner_attrs() -> &'static [&'static LateAttrs] {
    static OWNERS: std::sync::OnceLock<Vec<&'static LateAttrs>> = std::sync::OnceLock::new();
    OWNERS.get_or_init(|| crate::registry::services::<LateAttrs>().collect())
}
