//! Positional arguments for the independent integration and solve APIs.

use crate::{Args, Ctx, NativeError, Op, Result, Value};
use bela_core::Error;

fn positional(ctx: &Ctx<'_>, item: Value, shared: &[Value]) -> Result<Vec<Value>> {
    let unpack = |args| {
        if shared.is_empty() {
            Ok(args)
        } else {
            Err(NativeError::Core(Error::Type(
                "tuple entries cannot be combined with shared positional arguments".into(),
            )))
        }
    };
    let item = match item {
        Value::Tuple(args) => return unpack(args),
        other @ Value::Foreign(_) if ctx.host.is_tuple(&other)? => {
            return unpack(ctx.host.tuple_items(&other)?);
        }
        other => other,
    };
    let mut args = Vec::with_capacity(1 + shared.len());
    args.push(item);
    args.extend_from_slice(shared);
    Ok(args)
}

/// Run a batch descriptor in scalar-call order. A speculative region must
/// consist of jobs that can all be prepared without evaluation or callbacks.
/// A caller-only entry might observe effects of earlier calls, such as fresh
/// symbol numbering, so the whole batch then uses the scalar operation.
///
/// This is internal dispatch for batch descriptors, not an API for mapping
/// arbitrary operations or host callbacks onto workers.
pub fn run<Options, Request>(
    ctx: &Ctx<'_>,
    args: &Args,
    batch: &Op,
    scalar: &'static Op,
    parallel_options: impl FnOnce() -> Option<Options>,
    prepare: impl Fn(&[Value]) -> Option<Request>,
    parallel: impl Fn(&Options, &[Request]) -> Result<Option<Vec<Value>>>,
) -> Result<Value> {
    let position = |entry| positional(ctx, entry, &args.varargs);
    let invoke = |values| scalar.run(ctx, &crate::bind::bind(scalar, values, args.varkw.clone())?);
    let inputs = match args.value(0) {
        Value::List(items) | Value::Tuple(items) => items,
        other if ctx.host.is_generator(&other) || ctx.host.is_list_tuple(&other)? => {
            // Do not advance a generator or custom iterator past a failed
            // call or ahead of a callback that can change its behavior.
            let iter = ctx.host.iterator(&other)?;
            let mut answers = Vec::new();
            while let Some(entry) = ctx.host.next_item(&iter)? {
                answers.push(invoke(position(entry)?)?);
            }
            return Ok(Value::List(answers));
        }
        _ => {
            return Err(Error::Type(format!(
                "{} expects a list, tuple, or generator",
                batch.name
            ))
            .into());
        }
    };
    let options = if bela_core::par::may_run(inputs.len()) {
        parallel_options()
    } else {
        None
    };
    let Some(options) = options else {
        return Ok(Value::List(
            inputs
                .into_iter()
                .map(|entry| invoke(position(entry)?))
                .collect::<Result<_>>()?,
        ));
    };
    let originals: Vec<_> = inputs.into_iter().map(position).collect();
    let requests = originals
        .iter()
        .map(|entry| prepare(entry.as_ref().ok()?))
        .collect::<Option<Vec<_>>>();
    if let Some(requests) = requests
        && let Some(values) = parallel(&options, &requests)?
    {
        return Ok(Value::List(values));
    }
    Ok(Value::List(
        originals
            .into_iter()
            .map(|entry| invoke(entry?))
            .collect::<Result<_>>()?,
    ))
}
