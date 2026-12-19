//! Signature binding and declarative forwarding for native geometry methods.
//! Generated metadata is shared with the Python shells, not mathematical code.
use crate::objects::{Value, argument};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use bela_geometry::GArg;
use bela_geometry::class;
#[allow(unused_imports)]
use bela_geometry::prelude::*;

#[derive(Clone, Copy)]
pub(in crate::objects) enum D {
    Required,
    None,
    Int(i64),
    ExprInt(i64),
    Bool(bool),
    Float(f64),
    Str(&'static str),
    EmptyTuple,
}
#[derive(Clone, Copy)]
pub(in crate::objects) struct Parameter {
    name: &'static str,
    default: D,
}
pub(in crate::objects) const fn p(name: &'static str, default: D) -> Parameter {
    Parameter { name, default }
}
#[derive(Clone, Copy)]
enum Target {
    Receiver,
    None,
    Class,
}
#[derive(Clone, Copy)]
enum F {
    Param(usize),
    Receiver,
    Rest,
    Literal(D),
}
#[derive(Clone, Copy)]
enum Plan {
    Unsupported,
    Literal(D),
    Call(
        &'static str,
        Target,
        &'static [F],
        &'static [(&'static str, F)],
    ),
    Args,
    IterArgs,
    Member(&'static str),
    TupleMembers(&'static [&'static str]),
    Field(&'static [usize]),
    Length,
    FreeSymbols,
    Item(usize),
}
struct Signature<'a> {
    class: &'static str,
    name: &'static str,
    display: &'static str,
    params: &'a [Parameter],
    varargs: bool,
    bound: bool,
    receiver: Option<&'static str>,
    plan: Plan,
}
impl Signature<'_> {
    const fn with_receiver(mut self, receiver: Option<&'static str>) -> Self {
        self.receiver = receiver;
        self
    }
}
const fn sig<'a>(
    class: &'static str,
    name: &'static str,
    display: &'static str,
    params: &'a [Parameter],
    varargs: bool,
    bound: bool,
    plan: Plan,
) -> Signature<'a> {
    Signature {
        class,
        name,
        display,
        params,
        varargs,
        bound,
        receiver: if bound { Some("self") } else { None },
        plan,
    }
}
include!("../../dispatch/geometry/signatures.rs");

fn default(c: &Context, d: D) -> Result<Value> {
    Ok(match d {
        D::Required => return Err(Error::InvalidArgument("missing a required argument".into())),
        D::None => Value::None,
        D::Int(n) => Value::Int(n),
        D::ExprInt(n) => Value::Expr(c.integer(n)),
        D::Bool(b) => Value::Bool(b),
        D::Float(n) => Value::Float(n),
        D::Str(s) => Value::Str(s.into()),
        D::EmptyTuple => Value::Tuple(vec![]),
    })
}

fn quoted(names: &[&str]) -> String {
    let names = names.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>();
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        2 => format!("{} and {}", names[0], names[1]),
        n => format!("{}, and {}", names[..n - 1].join(", "), names[n - 1]),
    }
}

fn bind(
    c: &Context,
    sig: &Signature,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<(Vec<Value>, Vec<Value>)> {
    let n = sig.params.len();
    let mut values: Vec<Option<Value>> = vec![None; n];
    for (slot, v) in values.iter_mut().zip(args) {
        *slot = Some(v.clone());
    }
    let mut seen = std::collections::BTreeSet::new();
    for (key, value) in kw {
        if !seen.insert(key) {
            return Err(Error::Type(format!(
                "{}() got multiple values for keyword argument '{key}'",
                sig.display
            )));
        }
        if sig.receiver == Some(key.as_str()) {
            return Err(Error::Type(format!(
                "{}() got multiple values for argument '{key}'",
                sig.display
            )));
        }
        let Some(index) = sig.params.iter().position(|p| p.name == key) else {
            let candidates = sig
                .receiver
                .into_iter()
                .chain(sig.params.iter().map(|p| p.name))
                .collect::<Vec<_>>();
            return Err(Error::Type(crate::cpython::unexpected_keyword(
                sig.display,
                key,
                &candidates,
            )));
        };
        if values[index].is_some() {
            return Err(Error::Type(format!(
                "{}() got multiple values for argument '{key}'",
                sig.display
            )));
        }
        values[index] = Some(value.clone());
    }
    // Python validates keyword conflicts before excess positional arguments.
    if args.len() > n && !sig.varargs {
        let bound = usize::from(sig.bound);
        let min = sig
            .params
            .iter()
            .filter(|p| matches!(p.default, D::Required))
            .count()
            + bound;
        let max = n + bound;
        let expected = if min == max {
            max.to_string()
        } else {
            format!("from {min} to {max}")
        };
        let noun = if max == 1 { "argument" } else { "arguments" };
        let given = args.len() + bound;
        let verb = if given == 1 { "was" } else { "were" };
        return Err(Error::Type(format!(
            "{}() takes {expected} positional {noun} but {given} {verb} given",
            sig.display
        )));
    }
    let missing = sig
        .params
        .iter()
        .zip(&values)
        .filter(|(p, v)| v.is_none() && matches!(p.default, D::Required))
        .map(|(p, _)| p.name)
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        let noun = if missing.len() == 1 {
            "argument"
        } else {
            "arguments"
        };
        return Err(Error::Type(format!(
            "{}() missing {} required positional {noun}: {}",
            sig.display,
            missing.len(),
            quoted(&missing)
        )));
    }
    let values = values
        .into_iter()
        .zip(sig.params)
        .map(|(v, p)| v.map_or_else(|| default(c, p.default), Ok))
        .collect::<Result<Vec<_>>>()?;
    Ok((values, args.get(n..).unwrap_or_default().to_vec()))
}

fn forwarded(c: &Context, f: F, receiver: &Value, args: &[Value]) -> Result<Value> {
    match f {
        F::Param(i) => Ok(args[i].clone()),
        F::Receiver => Ok(receiver.clone()),
        F::Literal(d) => default(c, d),
        F::Rest => Err(Error::InvalidArgument(
            "variadic forwarding is positional only".into(),
        )),
    }
}

pub(in crate::objects) fn bind_function(
    c: &Context,
    display: &'static str,
    params: &[Parameter],
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Vec<Value>> {
    bind(
        c,
        &sig("", "", display, params, false, false, Plan::Unsupported),
        args,
        kw,
    )
    .map(|(args, _)| args)
}

pub(in crate::objects) fn bind_method(
    c: &Context,
    display: &'static str,
    params: &[Parameter],
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Vec<Value>> {
    let signature = sig("", "", display, params, false, true, Plan::Unsupported);
    bind(c, &signature, args, kw).map(|(args, _)| args)
}

pub(in crate::objects) fn validate_variadic_method(
    c: &Context,
    display: &'static str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<()> {
    let signature = sig("", "", display, &[], true, true, Plan::Unsupported);
    bind(c, &signature, args, kw).map(|_| ())
}

pub(in crate::objects) fn validate_copy(
    c: &Context,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<()> {
    let sig = sig(
        "Basic",
        "copy",
        "Basic.copy",
        &[],
        false,
        true,
        Plan::Unsupported,
    );
    bind(c, &sig, args, kw).map(|_| ())
}

/// None means no geometry descriptor was found, not a Python None result.
pub(in crate::objects) fn dispatch(
    c: &Context,
    e: &Expr,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let Some(g) = class(e) else { return Ok(None) };
    let found = g.mro().iter().find_map(|cls| {
        SIGNATURES
            .iter()
            .find(|s| s.class == *cls && s.name == name)
    });
    let Some(sig) = found else { return Ok(None) };
    if matches!(sig.plan, Plan::Unsupported) {
        return Err(Error::Unsupported(format!(
            "{} needs a native object/protocol adapter",
            sig.display
        )));
    }
    let (args, rest) = bind(c, sig, args, kw)?;
    let receiver = Value::Expr(e.clone());
    Ok(Some(match sig.plan {
        Plan::Literal(d) => default(c, d)?,
        Plan::Args => Value::tuple(crate::order::sympy_args(e)),
        Plan::IterArgs => {
            crate::objects::iter_value(c, &Value::tuple(crate::order::sympy_args(e)))?
        }
        Plan::Member(name) => crate::objects::method(c, &receiver, name, &[], &[])?,
        Plan::FreeSymbols => Value::Set(
            c.free_symbols(e)
                .into_iter()
                .map(Value::expression)
                .collect(),
        ),
        Plan::TupleMembers(names) => Value::Tuple(
            names
                .iter()
                .map(|name| crate::objects::method(c, &receiver, name, &[], &[]))
                .collect::<Result<_>>()?,
        ),
        Plan::Length => Value::Int(
            i64::try_from(e.args().len())
                .map_err(|_| Error::Overflow("geometry length does not fit int64".into()))?,
        ),
        Plan::Field(path) => {
            let mut value = e;
            for &index in path {
                value = value.args().get(index).ok_or_else(|| {
                    Error::InvalidArgument("invalid geometry field layout".into())
                })?;
            }
            Value::Expr(value.clone())
        }
        Plan::Item(i) => {
            let values = e
                .args()
                .iter()
                .cloned()
                .map(Value::expression)
                .collect::<Vec<_>>();
            crate::objects::sequence::get(&values, &args[i], true)?
        }
        Plan::Call(name, target, fwd, kw_fwd) => {
            let object = match target {
                Target::Receiver => GArg::Expr(e.clone()),
                Target::None => GArg::None,
                Target::Class => GArg::Str(g.name().into()),
            };
            let mut positional = Vec::new();
            for &f in fwd {
                if matches!(f, F::Rest) {
                    positional.extend(
                        rest.iter()
                            .map(|v| argument(c, v))
                            .collect::<Result<Vec<_>>>()?,
                    );
                } else {
                    positional.push(argument(c, &forwarded(c, f, &receiver, &args)?)?);
                }
            }
            let keywords = kw_fwd
                .iter()
                .map(|&(k, f)| {
                    Ok((
                        k.to_string(),
                        argument(c, &forwarded(c, f, &receiver, &args)?)?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            Value::from(c.geom_call(name, &object, &positional, &keywords, None)?)
        }
        Plan::Unsupported => unreachable!("checked before argument binding"),
    }))
}

#[cfg(test)]
#[path = "geometry_tests.rs"]
mod tests;
