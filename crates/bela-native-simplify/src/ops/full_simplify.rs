//! The `bela=` options of `simplify`.
use super::simplify::heuristics::simplify_dialect;
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::value::Value;

/// The largest graph of the equality search.
const NODES: i64 = 20_000;

fn invalid(msg: &str) -> NativeError {
    bela_core::Error::InvalidArgument(msg.into()).into()
}

fn mistyped(msg: &str) -> NativeError {
    bela_core::Error::Type(msg.into()).into()
}

/// `simplify` with `bela=`: `{"effort": "max"}`, or `{"full_simplify": True}`
/// with the same meaning and its budgets.
pub(super) fn opt_in(ctx: &Ctx<'_>, args: &Args) -> Option<Result<Value>> {
    let (_, options) = args.varkw.iter().find(|(k, _)| k == "bela")?;
    Some(with_options(ctx, args, options))
}

fn with_options(ctx: &Ctx<'_>, args: &Args, options: &Value) -> Result<Value> {
    let Some(Items::Mapping(items)) = ctx.host.items(options)? else {
        return Err(mistyped("bela must be a mapping of options"));
    };
    let (mut full, mut max) = (false, false);
    let (mut timeout, mut nodes) = (None, None);
    for (k, v) in items {
        match ctx.string_value(&k).as_deref() {
            Some("effort") => {
                if ctx.string_value(&v).as_deref() != Some("max") {
                    return Err(invalid("bela option 'effort' must be \"max\""));
                }
                max = true;
            }
            Some("full_simplify") => {
                if ctx.host.type_name(&v) != "bool" {
                    return Err(mistyped("bela option 'full_simplify' must be a bool"));
                }
                full = ctx.truthy(&v)?;
            }
            Some("timeout_ms") => timeout = Some(ctx.index(&v, "timeout_ms")?),
            Some("max_nodes") => nodes = Some(ctx.index(&v, "max_nodes")?),
            _ => return Err(invalid("unknown bela simplify option")),
        }
    }
    if !full && (timeout.is_some() || nodes.is_some()) {
        return Err(invalid("bela search budgets require full_simplify=True"));
    }
    if !full && !max {
        return simplify_dialect(ctx, args, None);
    }
    // The measure (argument 2) decides what is shortest.
    if [1, 3, 4, 5].iter().any(|&i| args.given(i).is_some())
        || args.varkw.iter().any(|(k, _)| k != "bela")
    {
        return Err(invalid(
            "other dialect options than measure are not accepted with effort=\"max\" or full_simplify=True",
        ));
    }
    // The time never decides the result; a budget of 0 turns the search off.
    let (timeout, nodes) = (timeout.unwrap_or(1), nodes.unwrap_or(NODES));
    if !(0..=2000).contains(&timeout) || !(0..=NODES).contains(&nodes) {
        return Err(invalid("bela search budget out of range"));
    }
    let effort = usize::try_from(nodes)
        .ok()
        .filter(|&nodes| nodes > 0 && timeout > 0);
    simplify_dialect(ctx, args, effort)
}
