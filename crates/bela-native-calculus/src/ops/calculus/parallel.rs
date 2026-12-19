//! Derivative entry planning; runtime owns scheduling, never derivative policy.
use crate::{Ctx, Result, Value};
use bela_core::{Expr, hash::ExprMap};

pub fn images(
    ctx: &Ctx<'_>,
    data: &[Expr],
    args: &[Value],
    kwargs: &[(&str, Value)],
) -> Result<Option<ExprMap<Expr>>> {
    // Do not hoist sympification hooks or mutable host converters out of
    // the serial per-entry calls. Native tuple/count specifications are safe.
    fn native(v: &Value) -> bool {
        match v {
            Value::Expr(e) => !e.needs_host(),
            Value::Int(_) => true,
            Value::Tuple(xs) | Value::List(xs) => xs.iter().all(native),
            _ => false,
        }
    }
    if !kwargs.is_empty() || args.is_empty() || !args.iter().all(native) {
        return Ok(None);
    }
    let vc = match super::variable_counts(ctx, args) {
        Ok(vc) => vc,
        Err(_) => return Ok(None),
    };
    if vc.is_empty()
        || vc.iter().any(|(v, n)| {
            bela_native_matrix_support::parallel::entries::container(v)
                || v.needs_host()
                || n.needs_host()
        })
    {
        return Ok(None);
    }
    bela_native_matrix_support::parallel::entries::run_with(
        ctx,
        data,
        false,
        |c, e| c.derivative_simplify(e, &vc, true, true).ok(),
        |e| {
            !bela_native_matrix_support::parallel::entries::container(e)
                && !ctx.host.overrides(&Value::Expr(e.clone()), "diff")
        },
    )
}

pub static PLANNER: crate::registry::EntryPlanner = crate::registry::EntryPlanner {
    operation: || &super::EXPR_DIFF,
    run: images,
};
