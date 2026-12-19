//! `PatternVariable(name, *, matches=None, default=None)`,
//! `pattern_variables("u v")`, and the run markers of patterns: `*u`
//! (iterating a pattern variable yields its marker) and `...`.
//! A pattern variable is an engine `Wild` symbol; its `matches=`
//! restriction and `default=` are the symbol's properties, so equal
//! variables are the same node and different restrictions make different
//! variables.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use bela_core::raw::FunctionRef;
use bela_core::{Error, Expr, Node, WildProperty};

use crate::op::{Lit, Op, Ty, kwonly, pos, posonly};
use crate::runtime_services::{PATTERN_SOURCE, PatternSource, PatternSourceOption as Source};
use crate::{Ctx, Result, Value};

/// A `matches=` restriction: a type or head, or a predicate.
#[derive(Debug)]
pub enum Matches {
    /// Applications of one function (`sin`): decided by the engine.
    Function(FunctionRef),
    /// Nodes with one head (`(x + y).head`): decided by the engine.
    Head(Expr),
    /// Instances of a host class (`Integer`, `Symbol`, `Add`), with the
    /// class's identity.
    Type(Value, u64),
    /// A host callable, with its identity; the value matches when it
    /// returns a true value.
    Predicate(Value, u64),
}

impl Matches {
    /// Decode `matches=`: the query forms of `find`, without plain
    /// subexpressions.
    pub fn new(c: &Ctx<'_>, v: &Value) -> Result<Self> {
        // A head is callable (it builds nodes) but is never a predicate.
        if let Some(h) = crate::ops::structure::head::HEAD.get(v) {
            return Ok(Matches::Head(h.template().clone()));
        }
        if let Some(f) = c.host.function_reference(v)? {
            return Ok(Matches::Function(f));
        }
        if c.host.is_type(v) {
            return Ok(Matches::Type(v.clone(), identity(c, v)));
        }
        if !matches!(v, Value::Expr(_)) && c.host.is_callable(v) {
            return Ok(Matches::Predicate(v.clone(), identity(c, v)));
        }
        Err(Error::Type("matches must be a type or head, or a predicate".into()).into())
    }

    /// The engine's own answer, for a function head; host restrictions
    /// are decided by the caller's hooks.
    pub fn applies_to(&self, e: &Expr) -> Option<bool> {
        match self {
            Matches::Function(FunctionRef::Builtin(f)) => {
                Some(matches!(e.node(), Node::Func(g, _) if g == f))
            }
            Matches::Function(FunctionRef::Head(h)) => {
                Some(matches!(e.node(), Node::Apply(g, _) if g == h))
            }
            Matches::Head(template) => Some(crate::ops::structure::head::same(template, e)),
            Matches::Type(..) | Matches::Predicate(..) => None,
        }
    }
}

/// The identity of a host restriction: the host's hash of the object
/// (for functions and classes, their identity), so the same predicate
/// given twice is the same restriction; the converted object's address
/// when the host cannot hash it.
fn identity(c: &Ctx<'_>, v: &Value) -> u64 {
    if let Value::Foreign(object) = v {
        return match c.host.hash_value(v) {
            Ok(h) => h as u64,
            Err(_) => Arc::as_ptr(object) as *const () as usize as u64,
        };
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{v:?}").hash(&mut h);
    h.finish()
}

impl WildProperty for Matches {
    fn id(&self) -> u64 {
        match self {
            Matches::Function(f) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                format!("{f:?}").hash(&mut h);
                h.finish()
            }
            Matches::Head(t) => crate::ops::structure::head::hash(t) ^ 0x6865_6164,
            Matches::Type(_, id) => id ^ 0x7479_7065,
            Matches::Predicate(_, id) => id ^ 0x7072_6564,
        }
    }

    fn test(&self, e: &Expr) -> bool {
        // Without a host, a host restriction matches nothing.
        self.applies_to(e).unwrap_or(false)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_alphanumeric() || ch == '_')
}

/// Spell an engine class, but not an unrelated user class with the same name.
fn class_source(c: &Ctx<'_>, value: &Value) -> Option<String> {
    let name = if let Value::Class(name) = value {
        // The value-only adapter takes these ordinary engine classes by name.
        if !matches!(
            name.as_ref(),
            "Basic" | "Expr" | "Integer" | "Rational" | "Float" | "Symbol" | "Add" | "Mul" | "Pow"
        ) {
            return None;
        }
        name.clone()
    } else {
        let class = c.host.class_identity(value).ok()?;
        let name = class.info().ok()?.name;
        if !name_ok(&name) {
            return None;
        }
        let binding = c
            .host
            .module_value("sympy_bela.sympy", &name, Value::None)
            .ok()?;
        if c.host.class_identity(&binding).ok()?.id() != class.id() {
            return None;
        }
        name
    };
    Some(format!("sympy_bela.sympy.{name}"))
}

fn function_source(c: &Ctx<'_>, head: &FunctionRef) -> Option<String> {
    let native = match head {
        FunctionRef::Builtin(f) => {
            bela_core::native_names::function(*f).map_or_else(|| f.name(), |(name, _)| name)
        }
        FunctionRef::Head(h) => h.name(),
    };
    let check = |module, name, fallback| {
        name_ok(name)
            && c.host
                .module_value(module, name, fallback)
                .is_ok_and(|binding| {
                    c.host
                        .function_reference(&binding)
                        .is_ok_and(|f| f.as_ref() == Some(head))
                })
    };
    let native_fallback = if crate::ops::find(&format!("native.{native}")).is_some() {
        Value::Function(head.clone())
    } else {
        Value::None
    };
    if check("sympy_bela", native, native_fallback) {
        Some(native.into())
    } else if matches!(head, FunctionRef::Builtin(_))
        && check(
            "sympy_bela.sympy",
            head.name(),
            Value::Class(Arc::from(head.name())),
        )
    {
        Some(format!("sympy_bela.sympy.{}", head.name()))
    } else {
        None
    }
}

fn pattern_source(c: &Ctx<'_>, e: &Expr) -> Option<Vec<Source>> {
    let Node::Symbol(s) = e.node() else {
        return None;
    };
    let wild = s.wild()?;
    if !wild.exclude.is_empty() {
        return None;
    }
    wild.properties
        .iter()
        .map(|property| {
            let property = property.as_any();
            if let Some(default) = property.downcast_ref::<bela_patterns::DefaultValue>() {
                return Some(Source::Default(default.0.clone()));
            }
            Some(match property.downcast_ref::<Matches>()? {
                Matches::Function(f) => match function_source(c, f) {
                    Some(name) => Source::MatchName(name),
                    None => match f {
                        FunctionRef::Head(head) => Source::MatchFunction(head.clone()),
                        FunctionRef::Builtin(_) => return None,
                    },
                },
                Matches::Head(template) => Source::MatchHead(template.clone()),
                Matches::Type(class, _) => Source::MatchName(class_source(c, class)?),
                Matches::Predicate(..) => return None,
            })
        })
        .collect()
}

static SOURCE: PatternSource = pattern_source;
static SOURCE_SERVICE: crate::registry::Service = crate::registry::Service {
    key: PATTERN_SOURCE,
    value: &SOURCE,
};
static SOURCE_EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&SOURCE_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { SOURCE_EXTENSION, }

/// A pattern variable named `name`, restricted by `matches` (if not None).
pub fn variable(c: &Ctx<'_>, name: &str, matches: &Value) -> Result<Expr> {
    variable_with_default(c, name, matches, &Value::None)
}

/// A pattern variable with a restriction and a default (each if not None).
pub fn variable_with_default(
    c: &Ctx<'_>,
    name: &str,
    matches: &Value,
    default: &Value,
) -> Result<Expr> {
    if !name_ok(name) {
        return Err(Error::InvalidArgument(format!(
            "a pattern variable name must be an identifier (it names a keyword argument), not {name:?}"
        ))
        .into());
    }
    let mut properties: Vec<Arc<dyn WildProperty>> = match matches {
        Value::None => Vec::new(),
        v => vec![Arc::new(Matches::new(c, v)?)],
    };
    if !matches!(default, Value::None) {
        properties.push(bela_patterns::default_property(c.sympify_expr(default)?));
    }
    let variable = c.core.wild(name, &[], Vec::new(), properties)?;
    Ok(c.core.register_native_pattern(name, variable)?)
}

pub static PATTERN_VARIABLE: Op = Op::function(
    "native.PatternVariable",
    "sympy_bela.ext.native.PatternVariable",
    &[
        pos("name", Ty::Str),
        kwonly("matches", Ty::Any, Lit::None),
        kwonly("default", Ty::Any, Lit::None),
    ],
    Ty::Basic,
    |c, a| {
        let name = c.string(&a.value(0), "name")?;
        Ok(Value::Expr(variable_with_default(
            c,
            &name,
            &a.value(1),
            &a.value(2),
        )?))
    },
);

pub static PATTERN_VARIABLES: Op = Op::function(
    "native.pattern_variables",
    "sympy_bela.ext.native.pattern_variables",
    &[pos("names", Ty::Str)],
    Ty::Any,
    |c, a| {
        let names = c.string(&a.value(0), "names")?;
        let items = names
            .split(|ch: char| ch == ',' || ch.is_whitespace())
            .filter(|n| !n.is_empty())
            .map(|n| variable(c, n, &Value::None).map(Value::Expr))
            .collect::<Result<Vec<_>>>()?;
        if items.is_empty() {
            return Err(Error::InvalidArgument("no pattern variable names given".into()).into());
        }
        Ok(Value::Tuple(items))
    },
);

/// A pattern argument: an expression, where `...` (in tuples and lists
/// too) is the unnamed run marker.
pub fn argument(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    match v {
        Value::Builtin("Ellipsis") => Ok(bela_patterns::ellipsis(c.core)?),
        Value::Tuple(items) | Value::List(items)
            if items.iter().any(|x| {
                matches!(
                    x,
                    Value::Builtin("Ellipsis") | Value::Tuple(_) | Value::List(_)
                )
            }) =>
        {
            let items = items
                .iter()
                .map(|x| argument(c, x))
                .collect::<Result<Vec<_>>>()?;
            Ok(c.core.tuple(&items)?)
        }
        _ => c.sympify_expr(v),
    }
}

/// `iter(u)` for a pattern variable: its run marker `*u`, once, so that
/// `f(first, *rest)` builds a pattern with a run. Other expressions are
/// not iterable.
pub static PATTERN_RUN: Op = Op::function(
    "native.pattern_run",
    "sympy_bela._runtime.pattern_run",
    &[posonly("variable", Ty::Expr)],
    Ty::Any,
    |c, a| {
        let v = a.expr(c, 0)?;
        if !bela_patterns::is_variable(&v) {
            return Err(Error::Type(format!(
                "'Expression' object is not iterable: only a pattern variable unpacks (as *u, a run of arguments), not {}",
                bela_core::display::to_str(&v)
            ))
            .into());
        }
        let mut marker = Some(bela_patterns::run_marker(c.core, &v)?);
        Ok(Value::iter(move || Ok(marker.take().map(Value::Expr))))
    },
);

crate::register_ops! { PATTERN_VARIABLE, PATTERN_VARIABLES, PATTERN_RUN }
