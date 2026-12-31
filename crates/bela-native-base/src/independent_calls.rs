//! Ordered dispatch for independent scalar calls.

use crate::{Args, Ctx, NativeError, Op, Result, Value};
use bela_core::{Error, par::IndependentValue};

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

/// Run a batch descriptor in scalar-call order. Only callback-free entries
/// can be prepared ahead. A caller-only entry is an ordering barrier, not a
/// reason to run adjacent independent work on the caller.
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
    parallel: impl Fn(&Options, &[Request]) -> Result<Option<Vec<Option<IndependentValue<Value>>>>>,
) -> Result<Value> {
    let position = |entry| positional(ctx, entry, &args.varargs);
    let invoke = |values| scalar.run(ctx, &crate::bind::bind(scalar, values, args.varkw.clone())?);
    let inputs = match args.value(0) {
        Value::List(items) | Value::Tuple(items) => items,
        other => {
            if ctx.host.builtin_type_is(&other, "str", false)? {
                return Err(Error::Type(format!(
                    "{} expects an iterable of items, not a string; wrap a single request in a list",
                    batch.name
                ))
                .into());
            }
            if matches!(other, Value::Expr(_)) {
                return Err(Error::Type(format!(
                    "{} expects an iterable of items, not a single expression; wrap it in a list",
                    batch.name
                ))
                .into());
            }
            // Do not advance an iterator past a failed call or ahead of a
            // callback that can change its behavior.
            let iter = ctx.host.iterator(&other)?;
            let mut answers = Vec::new();
            while let Some(entry) = ctx.host.next_item(&iter)? {
                answers.push(invoke(position(entry)?)?);
            }
            return Ok(Value::List(answers));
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
    // A foreign entry may implement tuple conversion via Python. Leave it
    // untouched until all preceding entries have committed their results.
    let mut inputs = inputs.into_iter().peekable();
    let mut answers = Vec::with_capacity(inputs.len());
    let mut jobs = Vec::new();
    let mut originals = Vec::new();
    while let Some(entry) = inputs.next() {
        let entry = position(entry)?;
        let Some(job) = prepare(&entry) else {
            answers.push(invoke(entry)?);
            continue;
        };
        originals.push(entry);
        jobs.push(job);
        while let Some(entry) = inputs.peek() {
            if matches!(entry, Value::Foreign(_)) {
                break;
            }
            let Ok(args) = position(entry.clone()) else {
                break;
            };
            let Some(job) = prepare(&args) else {
                break;
            };
            inputs.next();
            originals.push(args);
            jobs.push(job);
        }
        let candidates = if jobs.len() >= 2 {
            parallel(&options, &jobs)?
        } else {
            None
        };
        jobs.clear();
        let mut candidates = candidates.into_iter().flatten();
        for args in originals.drain(..) {
            if let Some(Some(value)) = candidates.next() {
                answers.push(value.accept());
            } else {
                // In-order replay of a warning or error can call Python and
                // change the settings for the rest of this run.
                candidates = None.into_iter().flatten();
                answers.push(invoke(args)?);
            }
        }
    }
    Ok(Value::List(answers))
}
