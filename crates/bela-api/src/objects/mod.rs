//! Typed native values and object dispatch, independent of either binding.
//!
//! Reuse the engine's existing value tree rather than projecting strings,
//! lists, dictionaries, matrices and nested None into expressions. Families
//! without a typed adapter retain the legacy expression projection explicitly.
use crate::geometry;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use bela_geometry::GArg;
use bela_geometry::GeomClass;
#[allow(unused_imports)]
use bela_geometry::prelude::*;

mod values;
pub use iteration::{iter_value, next_value};
pub use values::{
    ArrayValue, CallableValue, IteratorValue, KnowledgeBaseValue, MatrixValue, NativeCallable,
    Object, Value,
};
mod strings;
use strings as builtin_string;
mod matrix_methods;
mod ntheory;
use ntheory as number_theory;

mod geometry_methods;

/// Validate every expression before entering an engine algorithm, including
/// expressions inside sequences, dictionary keys/values and matrices.
pub fn validate(c: &Context, v: &Value) -> Result<()> {
    match v {
        Value::KnowledgeBase(kb) => {
            if !c.owns(&kb.owner) {
                return Err(Error::ContextMismatch);
            }
        }
        Value::Callable(callback) => {
            if !c.owns(&callback.owner) {
                return Err(Error::ContextMismatch);
            }
        }
        Value::Expr(e) if !c.owns(e) => return Err(Error::ContextMismatch),
        Value::Slice(bounds) => {
            for value in bounds.iter() {
                validate(c, value)?;
            }
        }
        Value::Iterator(iterator) => {
            if !c.owns(&iterator.owner) {
                return Err(Error::ContextMismatch);
            }
        }
        Value::Array(a) => {
            let state = a.parts()?;
            if let Some(shape) = &state.shape_value {
                validate(c, shape)?;
            }
            if let Some(raw) = &state.raw {
                for value in raw {
                    validate(c, value)?;
                }
            }
            for value in state.raw_sparse.values() {
                validate(c, value)?;
            }
            for (_, e) in bela_tensor::array::expr::entries(&state.array) {
                if !c.owns(&e) {
                    return Err(Error::ContextMismatch);
                }
            }
        }
        Value::Object(o) => validate(c, &Value::Expr(o.snapshot()?))?,
        Value::List(v)
        | Value::Tuple(v)
        | Value::SymbolicTuple(v)
        | Value::Set(v)
        | Value::FrozenSet(v) => {
            for x in v {
                validate(c, x)?;
            }
        }
        Value::Dict(v) | Value::DefaultIntDict(v) => {
            for (k, v) in v {
                validate(c, k)?;
                validate(c, v)?;
            }
        }
        Value::Matrix(m) => {
            if m.owner.as_ref().is_some_and(|e| !c.owns(e)) {
                return Err(Error::ContextMismatch);
            }
            for e in &m.snapshot()?.data {
                if !c.owns(e) {
                    return Err(Error::ContextMismatch);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn argument(c: &Context, v: &Value) -> Result<GArg> {
    Ok(match v {
        Value::Iterator(_)
        | Value::NotImplemented
        | Value::Callable(_)
        | Value::KnowledgeBase(_) => GArg::Other(v.type_name()?),
        Value::Object(o) => GArg::Expr(o.snapshot()?),
        Value::Slice(_) => GArg::Other("slice".into()),
        Value::None => GArg::None,
        Value::Bool(b) => GArg::Bool(*b),
        Value::Int(n) => GArg::Expr(c.integer(*n)),
        Value::Float(n) => GArg::Expr(c.float(*n)),
        Value::Complex(n) => GArg::Expr(builtin_complex::expression(c, *n)?),
        Value::BigInt(n) => GArg::Expr(c.integer(crate::Integer::from_big(n.clone()))),
        Value::Str(s) => GArg::Str(s.clone()),
        Value::Expr(e) if bela_matrices::expressions::is_explicit(e) => {
            GArg::Matrix(bela_core::matrix_node::to_matrix(e)?)
        }
        Value::Expr(e) => GArg::Expr(e.clone()),
        Value::List(v) => GArg::List(v.iter().map(|v| argument(c, v)).collect::<Result<_>>()?),
        Value::Tuple(v) | Value::SymbolicTuple(v) => {
            GArg::Seq(v.iter().map(|v| argument(c, v)).collect::<Result<_>>()?)
        }
        Value::Array(a) => {
            let state = a.parts()?;
            if state
                .raw
                .iter()
                .flatten()
                .chain(state.raw_sparse.values())
                .any(|v| matches!(v, Value::None))
            {
                return Err(Error::Unsupported(
                    "nullable array cells have no expression argument projection".into(),
                ));
            }
            GArg::Expr(bela_tensor::array::expr::pack_stored(c, state.array)?)
        }
        Value::Matrix(m) => GArg::Matrix(m.snapshot()?),
        Value::Dict(items) | Value::DefaultIntDict(items) => GArg::Mapping(
            items
                .iter()
                .map(|(key, value)| Ok((argument(c, key)?, argument(c, value)?)))
                .collect::<Result<_>>()?,
        ),
        Value::Set(_) => GArg::Other("set".into()),
        Value::FrozenSet(_) => GArg::Other("frozenset".into()),
    })
}

/// Explicitly request the old expression projection. Nested None cannot be
/// represented; callers needing it must keep the typed value instead.
pub fn to_expr(c: &Context, value: &Value) -> Result<Option<Expr>> {
    validate(c, value)?;
    geometry::value(c, value.native(c)?)
}

fn inputs(c: &Context, args: &[Value], kw: &[(String, Value)]) -> Result<()> {
    for v in args {
        validate(c, v)?;
    }
    for (_, v) in kw {
        validate(c, v)?;
    }
    Ok(())
}

fn unique_keywords(kw: &[(String, Value)], name: &str) -> Result<()> {
    let mut seen = std::collections::BTreeSet::new();
    for (key, _) in kw {
        if !seen.insert(key) {
            return Err(Error::Type(format!(
                "{name}() got multiple values for keyword argument '{key}'"
            )));
        }
    }
    Ok(())
}

/// Named functions and constructors. Geometry uses the original native value
/// API; other core functions currently retain their documented Expr projection.
pub fn call(c: &Context, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    inputs(c, args, kw)?;
    unique_keywords(kw, name)?;
    if name == "Tuple" {
        return tuples::construct(c, args, kw);
    }
    if let Some(value) = builtin_float::call(name, args, kw)? {
        return Ok(value);
    }
    if let Some(value) = number_theory::call(c, name, args, kw)? {
        return Ok(value);
    }
    if let Some(value) = knowledge_base::call(c, name, args, kw)? {
        return Ok(value);
    }
    if let Some(value) = sat::call(c, name, args, kw)? {
        return Ok(value);
    }
    if let Some(value) = ode_checks::call(c, name, args, kw)? {
        return Ok(value);
    }
    if name == "slice" {
        return indexing::construct_slice(args, kw);
    }
    if let Some(value) = array_methods::construct(c, name, args, kw)? {
        return Ok(value);
    }
    if let Some(value) = matrix_methods::construct(c, name, args, kw)? {
        return Ok(value);
    }
    if let Some(native) = match name {
        "geometry.rotate" => Some(("rotate_matrix", 1, 1)),
        "geometry.scale" => Some(("scale_matrix", 2, 3)),
        "geometry.translate" => Some(("translate_matrix", 2, 2)),
        _ => None,
    } {
        if !kw.is_empty() || !(native.1..=native.2).contains(&args.len()) {
            return Err(Error::Unsupported(
                "geometry transformation signature is not supported".into(),
            ));
        }
        let args = args
            .iter()
            .map(|v| argument(c, v))
            .collect::<Result<Vec<_>>>()?;
        return c
            .geom_call(native.0, &GArg::None, &args, &[], None)
            .map(Value::from);
    }
    if geometry::NAMES.contains(&name) {
        for (key, _) in kw {
            if !geometry::accepted_keywords(name).contains(&key.as_str()) {
                return Err(Error::Type(format!(
                    "{name}() got an unexpected keyword argument '{key}'"
                )));
            }
        }
        if name == "are_similar" && args.len() != 2 {
            return Err(Error::Type(
                "are_similar() takes exactly 2 arguments".into(),
            ));
        }
        let args = args
            .iter()
            .map(|v| argument(c, v))
            .collect::<Result<Vec<_>>>()?;
        let kw = kw
            .iter()
            .map(|(k, v)| Ok((k.clone(), argument(c, v)?)))
            .collect::<Result<Vec<_>>>()?;
        return if GeomClass::from_name(name).is_some() {
            Ok(Value::expression(c.geom_new(name, &args, &kw)?))
        } else {
            let name = if name == "intersection" {
                "intersection_fn"
            } else {
                name
            };
            c.geom_call(name, &GArg::None, &args, &kw, None)
                .map(Value::from)
        };
    }
    let (args, kw) = expression_arguments(c, args, kw)?;
    let kw = kw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect::<Vec<_>>();
    Ok(crate::call(c, name, &args, &kw)?.map_or(Value::None, Value::expression))
}

/// Owned arguments for engine crates that still consume expressions.
pub type ExpressionArguments = (Vec<Expr>, Vec<(String, Expr)>);

/// Legacy argument projection for engine crates that have not yet migrated.
pub fn expression_arguments(
    c: &Context,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<ExpressionArguments> {
    inputs(c, args, kw)?;
    unique_keywords(kw, "call")?;
    let required = |v: &Value| -> Result<Expr> {
        to_expr(c, v)?.ok_or_else(|| {
            Error::Unsupported("None argument needs a typed function adapter".into())
        })
    };
    Ok((
        args.iter().map(required).collect::<Result<_>>()?,
        kw.iter()
            .map(|(k, v)| Ok((k.clone(), required(v)?)))
            .collect::<Result<_>>()?,
    ))
}

/// Invoke an owned native callback without a host-runtime fallback.
pub fn invoke(
    c: &Context,
    callable: &Value,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    validate(c, callable)?;
    inputs(c, args, kw)?;
    unique_keywords(kw, "callback")?;
    let Value::Callable(callback) = callable else {
        return Err(Error::Type(format!(
            "'{}' object is not callable",
            callable.type_name()?
        )));
    };
    let result = callback.function.invoke(c, args, kw)?;
    validate(c, &result)?;
    Ok(result)
}

/// Native object methods/properties. Unknown families and keyword signatures
/// fail explicitly instead of silently discarding arguments or using Python.
pub fn method(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    validate(c, receiver)?;
    inputs(c, args, kw)?;
    if matches!(receiver, Value::Expr(_))
        && let Some(result) = matrix_methods::comparison(c, receiver, name, args, kw)?
    {
        return Ok(result);
    }
    if matches!(receiver, Value::Int(_) | Value::BigInt(_) | Value::Bool(_)) {
        return builtin_int::method(receiver, name, args, kw);
    }
    if let Value::Complex(n) = receiver {
        return builtin_complex::method(*n, name, args, kw);
    }
    if let Value::Float(n) = receiver {
        return builtin_float::method(*n, name, args, kw);
    }
    if let Value::Str(value) = receiver
        && let Some(result) = builtin_string::method(c, value, name, args, kw)?
    {
        return Ok(result);
    }
    if let Value::KnowledgeBase(kb) = receiver {
        return knowledge_base::method(c, kb, name, args, kw);
    }
    if name == "__call__" && matches!(receiver, Value::Callable(_)) {
        return invoke(c, receiver, args, kw);
    }
    if matches!(receiver, Value::Iterator(_)) && matches!(name, "send" | "close") {
        return iteration::lifecycle(c, receiver, name, args, kw);
    }
    if matches!(name, "__iter__" | "__next__") && iteration::supports(receiver) {
        return iteration::method(c, receiver, name, args, kw);
    }
    if let Some(value) = mapping::method(c, receiver, name, args, kw)? {
        return Ok(value);
    }
    if matches!(receiver, Value::DefaultIntDict(_)) {
        return Err(Error::Unsupported(format!(
            "defaultdict method '{name}' needs a native mapping protocol adapter"
        )));
    }
    if let Some(value) = tuples::method(c, receiver, name, args, kw)? {
        return Ok(value);
    }
    if let Some(value) = sequence::method(c, receiver, name, args, kw)? {
        return Ok(value);
    }
    if let Value::Slice(bounds) = receiver {
        return indexing::slice_method(c, bounds, name, args, kw);
    }
    if let Value::Array(array) = receiver {
        return array_methods::mutable_method(c, array, name, args, kw);
    }
    if let Value::Matrix(matrix) = receiver {
        return matrix_methods::method(c, matrix, name, args, kw);
    }
    if let Value::Object(object) = receiver {
        if name == "copy" {
            geometry_methods::validate_copy(c, args, kw)?;
            let snapshot = object.snapshot()?;
            let args = snapshot
                .args()
                .iter()
                .cloned()
                .map(GArg::Expr)
                .collect::<Vec<_>>();
            return Ok(Value::expression(c.geom_new(
                "RegularPolygon",
                &args,
                &[],
            )?));
        }
        if name == "spin" {
            // Snapshot arguments before locking self: they may alias self,
            // including through nested containers. Never recursively lock it.
            let args = args.iter().map(Value::frozen).collect::<Result<Vec<_>>>()?;
            let kw = kw
                .iter()
                .map(|(k, v)| Ok((k.clone(), v.frozen()?)))
                .collect::<Result<Vec<_>>>()?;
            let mut state = object.lock()?;
            let result = geometry_methods::dispatch(c, &state, name, &args, &kw)?
                .ok_or_else(|| Error::Unsupported("missing native mutation adapter".into()))?;
            let updated = to_expr(c, &result)?
                .ok_or_else(|| Error::Unsupported("mutation did not return state".into()))?;
            if let Some(error) = crate::take_pending_error() {
                return Err(error);
            }
            *state = updated;
            return Ok(Value::None);
        }
        return method(c, &Value::Expr(object.snapshot()?), name, args, kw);
    }
    if name == "spin" && matches!(receiver, Value::Expr(_)) {
        return Err(Error::Unsupported(
            "mutation requires a stateful object value".into(),
        ));
    }
    // Keep legacy args/printing available for immutable constructor snapshots;
    // mutable object protocols need a separate stateful value representation.
    // Mathematical class overrides (e.g. Curve.free_symbols) precede Basic.
    if let Value::Expr(e) = receiver
        && !matches!(name, "args" | "__str__")
        && bela_geometry::is_geom(e)
        && let Some(value) = geometry_methods::dispatch(c, e, name, args, kw)?
    {
        return Ok(value);
    }
    if let Value::Expr(e) = receiver {
        if let Some(result) = array_methods::method(c, e, name, args, kw)? {
            return Ok(result);
        }
        if matches!(name, "args" | "free_symbols" | "__str__") {
            if !args.is_empty() || !kw.is_empty() {
                return Err(Error::Type(format!("{name} takes no arguments")));
            }
            return Ok(match name {
                "args" => Value::tuple(crate::order::sympy_args(e)),
                "free_symbols" => {
                    Value::Set(c.free_symbols(e).into_iter().map(Value::Expr).collect())
                }
                _ => Value::Str(crate::display::to_str_checked(e)?),
            });
        }
        if matches!(
            name,
            "diff"
                | "integrate"
                | "expand"
                | "subs"
                | "xreplace"
                | "simplify"
                | "factor"
                | "cancel"
                | "together"
                | "powsimp"
                | "ratsimp"
                | "radsimp"
        ) {
            let mut all = vec![receiver.clone()];
            all.extend_from_slice(args);
            return call(c, name, &all, kw);
        }
    }
    if let Value::Expr(e) = receiver
        && bela_geometry::is_geom(e)
    {
        if !kw.is_empty() {
            return Err(Error::Unsupported(
                "no keyword signature for this geometry descriptor".into(),
            ));
        }
        let args = args
            .iter()
            .map(|v| argument(c, v))
            .collect::<Result<Vec<_>>>()?;
        return c
            .geom_call(name, &GArg::Expr(e.clone()), &args, &[], None)
            .map(Value::from);
    }
    Err(Error::Unsupported(
        "no native object-method adapter for this value".into(),
    ))
}

#[cfg(test)]
mod tests;

mod containers;
use containers::{array_methods, mapping, sequence, tuples};

mod numbers;
use numbers::{builtin_complex, builtin_float, builtin_int};

mod protocols;
use protocols::{formatting, indexing, iteration, truth};

mod logic;
use logic::{knowledge_base, sat};

mod solvers;
use solvers::ode_checks;
