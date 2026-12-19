//! `type(value)(*args)` (G29, contract A7.10): rebuilding a value of the
//! same class from new contents, as the source's `type(expr)(items)` does
//! (`EPath`, `iterables` helpers).
//!
//! With a runtime, `type(value)` is the runtime's class and is called.
//! Natively a builtin container has no fabricated Python class: its
//! builtin constructor runs here, with CPython's argument rules
//! (`list(iterable=())`, `tuple(...)`, `str(obj)`, `bytes(ints)`,
//! `dict(mapping_or_pairs, **kw)`, `OrderedDict(...)`, `defaultdict`'s
//! factory first, `set(...)`, `frozenset(...)`). Registered native
//! instances call their class as [`super::base::construct`] does.
use bela_core::Error;

use super::base::{construct, type_of};
use super::{dict, list, set};
use crate::{Ctx, Result, Value};

/// The builtin class of a native container value, if it is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Builtin {
    List,
    Tuple,
    Str,
    Bytes,
    Dict(dict::Flavor),
    Set(set::Flavor),
}

fn builtin(value: &Value) -> Result<Option<Builtin>> {
    Ok(Some(match value {
        Value::List(_) => Builtin::List,
        Value::Tuple(_) => Builtin::Tuple,
        Value::Str(_) => Builtin::Str,
        Value::Bytes(_) => Builtin::Bytes,
        Value::Dict(_) => Builtin::Dict(dict::Flavor::Dict),
        Value::Set(_) => Builtin::Set(set::Flavor::Set),
        Value::FrozenSet(_) => Builtin::Set(set::Flavor::FrozenSet),
        v if list::of(v).is_some() && super::instance::of(v).is_none() => Builtin::List,
        v if super::instance::of(v).is_none() && dict::of(v).is_some() => {
            Builtin::Dict(dict::flavor(&dict::of(v).expect("a dict"))?)
        }
        v if super::instance::of(v).is_none() && set::of(v).is_some() => {
            Builtin::Set(set::flavor(&set::of(v).expect("a set"))?)
        }
        _ => return Ok(None),
    }))
}

/// `type(value)(*args, **kwargs)`.
pub fn construct_like(
    c: &Ctx<'_>,
    value: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(kind) = builtin(value)?
    {
        return construct_builtin(c, kind, args, kwargs);
    }
    construct(c, &type_of(c, value)?, args, kwargs)
}

fn type_error(message: String) -> crate::NativeError {
    Error::Type(message).into()
}

/// At most one positional argument and no keywords, as `list`, `tuple`,
/// `set` and `frozenset` take.
fn one_iterable(name: &str, args: Vec<Value>, kwargs: &[(String, Value)]) -> Result<Option<Value>> {
    if !kwargs.is_empty() {
        return Err(type_error(format!("{name}() takes no keyword arguments")));
    }
    if args.len() > 1 {
        return Err(type_error(format!(
            "{name} expected at most 1 argument, got {}",
            args.len()
        )));
    }
    Ok(args.into_iter().next())
}

fn construct_builtin(
    c: &Ctx<'_>,
    kind: Builtin,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let items = |v: Option<Value>| -> Result<Vec<Value>> {
        match v {
            Some(v) => super::iter::items(c, &v),
            None => Ok(Vec::new()),
        }
    };
    match kind {
        Builtin::List => {
            let v = one_iterable("list", args, &kwargs)?;
            Ok(Value::Shared(list::new(items(v)?).object()))
        }
        Builtin::Tuple => {
            let v = one_iterable("tuple", args, &kwargs)?;
            Ok(Value::Tuple(items(v)?))
        }
        Builtin::Set(flavor) => {
            let name = match flavor {
                set::Flavor::Set => "set",
                set::Flavor::FrozenSet => "frozenset",
            };
            let v = one_iterable(name, args, &kwargs)?;
            Ok(Value::Shared(
                set::from_items(c, flavor, items(v)?)?.object(),
            ))
        }
        Builtin::Str => {
            if !kwargs.is_empty() || args.len() > 1 {
                // `str(object, encoding, errors)` decodes bytes: not native.
                return Err(Error::Unsupported("str() with an encoding natively".into()).into());
            }
            match args.into_iter().next() {
                None => Ok(Value::str("")),
                Some(v @ Value::Str(_)) => Ok(v),
                Some(v) => Ok(Value::str(&c.host.to_str(&v)?)),
            }
        }
        Builtin::Bytes => {
            if !kwargs.is_empty() || args.len() > 1 {
                return Err(Error::Unsupported("bytes() with an encoding natively".into()).into());
            }
            let mut bytes = Vec::new();
            for value in items(args.into_iter().next())? {
                let integer = c.host.index_integer(&value)?;
                let byte = integer
                    .to_i64()
                    .and_then(|v| u8::try_from(v).ok())
                    .ok_or_else(|| {
                        Error::InvalidArgument("bytes must be in range(0, 256)".into())
                    })?;
                bytes.push(byte);
            }
            Ok(Value::Bytes(bytes.into()))
        }
        // `defaultdict(default_factory=None, /, *args, **kwargs)`: the
        // first argument is the factory, never items.
        Builtin::Dict(dict::Flavor::DefaultDict) => super::init::default_dict(c, &args, &kwargs),
        Builtin::Dict(flavor) => {
            let object = Value::Shared(dict::new(flavor).object());
            super::init::builtin_init(c, &object, &args, &kwargs)?;
            Ok(object)
        }
    }
}

/// `Add(*args, evaluate=...)`, `Mul(...)` for a class value naming a
/// primitive expression class (G32, `Unevaluated`): SymPy's
/// `AssocOp.__new__(cls, *args, evaluate=None, _sympify=True)`, natively
/// core's associative constructor. None when `class` is not one of them.
pub fn call_expression_class(
    c: &Ctx<'_>,
    class: &Value,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Option<Result<Value>> {
    let Value::Class(name) = class else {
        return None;
    };
    let mul = match name.rsplit('.').next().unwrap_or(name) {
        "Add" => false,
        "Mul" => true,
        _ => return None,
    };
    Some((|| {
        let mut evaluate = true;
        let mut sympify = true;
        for (k, v) in kwargs {
            match k.as_str() {
                "evaluate" if !v.is_none() => evaluate = c.host.truthy(v)?,
                "evaluate" => {}
                "_sympify" => sympify = c.host.truthy(v)?,
                other => {
                    return Err(type_error(format!(
                        "AssocOp.__new__() got an unexpected keyword argument '{other}'"
                    )));
                }
            }
        }
        let exprs = args
            .iter()
            .map(|a| {
                if sympify {
                    c.strict_sympify(a)
                } else {
                    c.basic(a)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let e =
            c.core
                .assoc_constructor(exprs, mul, evaluate, bela_core::AssocSignature::Default)?;
        Ok(Value::Expr(e))
    })())
}
