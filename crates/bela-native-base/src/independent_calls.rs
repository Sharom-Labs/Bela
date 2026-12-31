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
    let keywords = || args.varkw.iter().map(|(k, v)| (k.as_str(), v.clone()));
    let finish = |bound: Args| {
        let value = scalar.run(ctx, &bound)?;
        if let Some(error) = bela_core::take_pending_error() {
            return Err(error.into());
        }
        ctx.host.check_runtime_signals()?;
        Ok(value)
    };
    let invoke = |values| finish(crate::bind::bind(scalar, values, keywords())?);
    let invoke_item = |entry| {
        if matches!(entry, Value::Tuple(_) | Value::Foreign(_)) {
            return invoke(position(entry)?);
        }
        // A bare entry needs no temporary positional vector, even when
        // several arguments are shared across the entire batch.
        let mut values = std::iter::once(entry).chain(args.varargs.iter().cloned());
        finish(crate::bind::bind_with(
            scalar,
            1 + args.varargs.len(),
            |_| Ok(values.next().expect("one entry and the shared arguments")),
            keywords(),
        )?)
    };
    let inputs = match args.given(0).expect("bound items") {
        Value::List(items) | Value::Tuple(items) => items,
        other => {
            if ctx.host.builtin_type_is(other, "str", false)? {
                return Err(Error::Type(format!(
                    "{} expects an iterable of items, not a string; wrap a single request in a list",
                    batch.name
                ))
                .into());
            }
            if ctx.host.is_expression(other)? {
                return Err(Error::Type(format!(
                    "{} expects an iterable of items, not a single expression; wrap it in a list",
                    batch.name
                ))
                .into());
            }
            // Do not advance an iterator past a failed call or ahead of a
            // callback that can change its behavior.
            let iter = ctx.host.iterator(other)?;
            let mut answers = Vec::new();
            while let Some(entry) = ctx.host.next_item(&iter)? {
                answers.push(invoke_item(entry)?);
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
                .iter()
                .cloned()
                .map(invoke_item)
                .collect::<Result<_>>()?,
        ));
    };
    // A foreign entry may implement tuple conversion via Python. Leave it
    // untouched until all preceding entries have committed their results.
    let mut inputs = inputs.iter().cloned().peekable();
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

/// The docstring of the batch of `$scalar` calls, with an example.
#[macro_export]
macro_rules! independent_call_documentation {
    ($scalar:literal, $example:literal) => {
        Some(concat!(
            "Call ``",
            $scalar,
            "`` for each item, and return the results as a list.\n\n",
            "``items`` is an iterable, and the results have its order. Each is what the\n",
            "single call returns. The arguments after ``items`` go to every call.\n",
            "An item can also be a tuple with all the positional arguments of its own\n",
            "call; then give no others after ``items``. Keyword arguments always go to\n",
            "every call.\n\n",
            "If a call raises an exception, the first one in the order of the items is\n",
            "raised, and there is no partial list. A single string or expression as\n",
            "``items`` is a ``TypeError``: put it in a list.\n\n",
            "Bela uses one thread by default. ``with set_num_threads(4):``, or the\n",
            "environment variable ``BELA_THREADS=4`` at the start, lets it work on\n",
            "several large items at once. The results are the same.\n\n",
            "Examples\n========\n\n",
            $example,
        ))
    };
}

/// A batch exposing the scalar descriptor's arguments after its collection.
#[macro_export]
macro_rules! independent_call {
    ($id:ident, $name:literal, $scalar:ident, $minimum:expr, $eligible:expr,
     $scalar_name:literal, $example:literal) => {
        pub static $id: $crate::Op = $crate::Op::function(
            $name,
            concat!("sympy_bela.", $name),
            &[
                $crate::op::pos("items", $crate::op::Ty::Any),
                $crate::op::varargs("args", $crate::op::Ty::Any),
                $crate::op::varkw("kwargs"),
            ],
            $crate::op::Ty::Any,
            |ctx, args| {
                $crate::independent_calls::run_native(
                    ctx, args, &$id, &$scalar, $minimum, $eligible,
                )
            },
        )
        .source_documentation($crate::independent_call_documentation!(
            $scalar_name,
            $example
        ));
    };
}

/// Plain scalar expression trees. Owners can opt in additional structural
/// heads explicitly. Opaque objects and user callbacks never leave the caller.
pub fn scalar_tree(expr: &bela_core::Expr, extra: &[bela_core::Compound]) -> bool {
    use bela_core::{Node, traverse::has_where};
    !expr.needs_host()
        && !has_where(expr, |e| match e.node() {
            Node::Number(_)
            | Node::Special(_)
            | Node::Symbol(_)
            | Node::Add(_)
            | Node::Mul(_)
            | Node::Pow(_)
            | Node::Func(..)
            | Node::Apply(..) => false,
            Node::Compound(kind, _) => !extra.contains(kind),
            _ => true,
        })
}

/// Values the native adapter can read without calling the embedding runtime.
fn portable(value: &Value) -> bool {
    match value {
        Value::Expr(expr) => !expr.needs_host(),
        Value::None | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Str(_) => true,
        Value::Tuple(xs) => xs.iter().all(portable),
        _ => false,
    }
}

// Unlike NativeHost, a speculative host cannot silently discard warnings.
// Even if scalar code catches a warning service error, replay on the caller.
#[derive(Default)]
struct WorkerHost(std::cell::Cell<bool>);

impl crate::Host for WorkerHost {
    fn warning(&self, _: &str, _: &str, _: &str, _: usize) -> Result<()> {
        self.0.set(true);
        Ok(())
    }

    fn deprecation_warning(&self, _: &str, _: &str, _: &str, _: i64) -> Result<()> {
        self.0.set(true);
        Ok(())
    }
}

struct NativeAnswer(Value);

impl bela_core::par::Exprs for NativeAnswer {
    fn each_expr(&self, visit: &mut dyn FnMut(&bela_core::Expr) -> bool) -> bool {
        fn walk(value: &Value, visit: &mut dyn FnMut(&bela_core::Expr) -> bool) -> bool {
            match value {
                Value::Expr(e) => visit(e),
                Value::List(xs) | Value::Tuple(xs) => xs.iter().any(|x| walk(x, visit)),
                _ => false,
            }
        }
        walk(&self.0, visit)
    }
}

fn transferable_answer(v: &Value) -> bool {
    match v {
        Value::List(xs) | Value::Tuple(xs) => xs.iter().all(transferable_answer),
        v => portable(v),
    }
}

/// Count a small node budget without allocating a traversal stack. The
/// remaining budget bounds the recursion depth, even for a skewed tree.
fn reaches_node_budget(expr: &bela_core::Expr, minimum: usize) -> bool {
    fn reaches(exprs: &[bela_core::Expr], remaining: &mut usize) -> bool {
        if exprs.len() >= *remaining {
            return true;
        }
        *remaining -= exprs.len();
        for expr in exprs {
            let children = expr.node().args();
            if !children.is_empty() && reaches(children, remaining) {
                return true;
            }
        }
        false
    }
    let root = std::slice::from_ref(expr);
    if minimum > 256 {
        return bela_core::par::size_at_least(root, minimum);
    }
    let mut remaining = minimum;
    reaches(root, &mut remaining)
}

/// Dispatch audited native shapes through their scalar kernel. `eligible`
/// must also account for differences between the caller's host and NativeHost,
/// such as overrides, construction modes, and options interpreted by Python.
pub fn run_native(
    ctx: &Ctx<'_>,
    args: &Args,
    batch: &Op,
    scalar: &'static Op,
    minimum: Option<usize>,
    eligible: impl Fn(&Ctx<'_>, &Args) -> bool,
) -> Result<Value> {
    use bela_core::par;
    let c = ctx.core;
    let large =
        |value: &Value, minimum| matches!(value, Value::Expr(e) if reaches_node_budget(e, minimum));
    run(
        ctx,
        args,
        batch,
        scalar,
        || {
            let minimum = minimum?;
            let (Some(Value::List(items)) | Some(Value::Tuple(items))) = args.given(0) else {
                return None;
            };
            // Sample across long collections before paying for preparation.
            // Sparse expensive entries can stay on the caller; checking every
            // tree here would tax short requests even without a work region.
            let stride = 1 + items.len().saturating_sub(1) / 5;
            (args.varkw.iter().all(|(_, v)| portable(v))
                && items
                    .iter()
                    .step_by(stride)
                    .chain(items.last())
                    .any(|item| match item {
                        Value::Tuple(values) => values.first().is_some_and(|v| large(v, minimum)),
                        v => large(v, minimum),
                    }))
            .then_some(minimum)
        },
        |values| {
            if !values.iter().all(portable) {
                return None;
            }
            let bound = crate::bind::bind_with(
                scalar,
                values.len(),
                |i| Ok(values[i].clone()),
                args.varkw.iter().map(|(k, v)| (k.as_str(), v.clone())),
            )
            .ok()?;
            eligible(ctx, &bound).then_some(bound)
        },
        |minimum, requests| {
            if !requests
                .iter()
                .any(|a| a.given(0).is_some_and(|v| large(v, *minimum)))
                || !ctx
                    .host
                    .global_assumptions()
                    .is_ok_and(|facts| facts.is_empty())
            {
                return Ok(None);
            }
            crate::par::prepare_workers();
            let results = ctx.detached(|| {
                par::try_map_independent(requests, |a| {
                    let host = WorkerHost::default();
                    let native = Ctx::new(c, &host);
                    let value = scalar.run(&native, a).ok()?;
                    (!host.0.get() && transferable_answer(&value)).then_some(NativeAnswer(value))
                })
            })?;
            Ok(Some(
                results
                    .into_iter()
                    .map(|v| v.map(|answer| answer.map(|v| v.0)))
                    .collect(),
            ))
        },
    )
}
