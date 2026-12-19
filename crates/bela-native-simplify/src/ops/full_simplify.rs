//! Full simplification behind the explicit SymPy compatibility option.
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::Lit;

use crate::value::Value;
use bela_fullsimplify::{Options, Stop, full_simplify_seeded};
use std::{cell::RefCell, rc::Rc, time::Instant};

fn count_core_simplify(expr: &bela_core::Expr) -> bela_core::Result<bela_core::Expr> {
    expr.context()
        .simplify(expr, bela_core::build_simplify::SimplifyOpts::default())
}

fn invalid(msg: &str) -> NativeError {
    bela_core::Error::InvalidArgument(msg.into()).into()
}
fn watchdog_expired() -> NativeError {
    bela_core::Error::Runtime("FullSimplify emergency watchdog expired".into()).into()
}

fn run(ctx: &Ctx<'_>, expr: &Value, timeout: &Value, nodes: &Value) -> Result<Value> {
    let timeout = ctx.index(timeout, "timeout_ms")?;
    let nodes = ctx.index(nodes, "max_nodes")?;
    if !(0..=2000).contains(&timeout) || !(0..=20_000).contains(&nodes) {
        return Err(invalid("FullSimplify budget out of range"));
    }
    let expr = ctx.sympify_expr(expr)?;
    if super::simplify::heuristics::has_periodic_piecewise_guard(&expr) {
        return Ok(Value::Expr(expr));
    }
    // Keep the legacy zero opt-out. Positive timeout_ms settings no longer
    // ration the search: scheduling must not select the result.
    let options = Options {
        nodes: nodes as usize,
        ..Options::default()
    };
    let start = Instant::now();
    let input = Value::Expr(expr.clone());
    let baseline = super::simplify::heuristics::simplify_default(ctx, &input)?;
    let Value::Expr(baseline) = baseline else {
        return Ok(baseline);
    };
    if nodes == 0 || timeout == 0 || expr.needs_host() {
        return Ok(Value::Expr(baseline));
    }
    if start.elapsed() >= options.timeout {
        bela_core::interrupt::note_cut_short();
        return Err(watchdog_expired());
    }
    let captured = Rc::new(RefCell::new(Vec::new()));
    let sink = captured.clone();
    let count_core = expr.context();
    // Observation uses the existing pure-measure hook, which may disable
    // dialect fast paths. It can never supply the compatibility floor.
    let _ = bela_simplify::settings::with_pure_simplify_measure(
        Rc::new(move |candidate| {
            let mut seen = sink.borrow_mut();
            if seen.len() < 32 && !seen.contains(candidate) {
                seen.push(candidate.clone());
            }
            drop(seen);
            count_core.count_ops(candidate) as f64
        }),
        || count_core_simplify(&expr),
    );
    let outcome = full_simplify_seeded(&expr, &baseline, &captured.borrow(), options, start);
    if outcome.stop == Stop::Timeout {
        return Err(watchdog_expired());
    }
    Ok(Value::Expr(outcome.value))
}

pub(super) fn opt_in(ctx: &Ctx<'_>, args: &Args) -> Option<Result<Value>> {
    let (_, options) = args.varkw.iter().find(|(k, _)| k == "bela")?;
    Some((|| {
        let Some(Items::Mapping(items)) = ctx.host.items(options)? else {
            return Err(bela_core::Error::Type("bela must be a mapping of options".into()).into());
        };
        let mut enabled = false;
        let mut timeout = None;
        let mut nodes = None;
        for (k, v) in items {
            match ctx.string_value(&k).as_deref() {
                Some("full_simplify") => {
                    if ctx.host.type_name(&v) != "bool" {
                        return Err(bela_core::Error::Type(
                            "bela option 'full_simplify' must be a bool".into(),
                        )
                        .into());
                    }
                    enabled = ctx.truthy(&v)?;
                }
                Some("timeout_ms") => timeout = Some(v),
                Some("max_nodes") => nodes = Some(v),
                _ => return Err(invalid("unknown bela simplify option")),
            }
        }
        if !enabled {
            if timeout.is_some() || nodes.is_some() {
                return Err(invalid("bela search budgets require full_simplify=True"));
            }
            return super::simplify::heuristics::simplify_dialect(ctx, args);
        }
        if (1..6).any(|i| args.given(i).is_some()) || args.varkw.iter().any(|(k, _)| k != "bela") {
            return Err(invalid(
                "dialect options are not accepted with FullSimplify",
            ));
        }
        run(
            ctx,
            &args.value(0),
            &timeout.unwrap_or_else(|| Lit::Int(250).value()),
            &nodes.unwrap_or_else(|| Lit::Int(20_000).value()),
        )
    })())
}
