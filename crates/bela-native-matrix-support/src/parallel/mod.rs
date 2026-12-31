//! Matrix entry worker plans; bodies moved without eligibility changes.
use bela_core::{Expr, Node};
use bela_native_base::{Ctx, Result, Value};
pub mod entries;
pub mod refs;
use crate::MatrixHost as _;
pub use entries::{applyfunc_images, each_images, subs_images};
/// Whether a region could run here at all: more than one thread, not on a
/// worker, at least two items. One thread-local and one atomic load.
#[inline]
fn may_run(items: usize) -> bool {
    items >= 2 && bela_core::par::threads() > 1 && !bela_core::par::in_worker()
}

/// `MatrixBase._eval_simplify`'s entries, each `simplify(entry, ratio=...,
/// rational=..., inverse=..., doit=...)` with the default measure, on the
/// pool; `None` when the serial loop must run (one thread, an option or
/// entry the host takes part in, units in use).
pub fn simplify_entries(
    ctx: &Ctx<'_>,
    entries: &[Expr],
    ratio: &Value,
    rational: &Value,
    inverse: &Value,
    doit: &Value,
) -> Result<Option<Vec<Expr>>> {
    let Some(opts) = simplify_plan(ctx, entries, ratio, rational, inverse, doit)? else {
        return Ok(None);
    };
    bela_native_base::par::prepare_workers();
    let c = ctx.core;
    Ok(Some(bela_core::par::map_exprs(entries, |x| {
        c.simplify(x, opts)
    })?))
}

/// The engine's options for `simplify(entry, ratio=..., rational=...,
/// inverse=..., doit=...)` with the default measure, when every entry's
/// `simplify` is the engine's alone and a region may run; else `None`.
pub fn simplify_plan(
    ctx: &Ctx<'_>,
    entries: &[Expr],
    ratio: &Value,
    rational: &Value,
    inverse: &Value,
    doit: &Value,
) -> Result<Option<bela_core::build_simplify::SimplifyOpts>> {
    if !may_run(entries.len()) {
        return Ok(None);
    }
    // Plain option values only: their conversions can't call user code.
    let ratio = match ratio {
        Value::Float(x) if x.is_finite() => *x,
        _ => return Ok(None),
    };
    let rational = match rational {
        Value::None => None,
        Value::Bool(b) => Some(*b),
        _ => return Ok(None),
    };
    let (Value::Bool(inverse), Value::Bool(doit)) = (inverse, doit) else {
        return Ok(None);
    };
    // With a units registry (always, in Python), `simplify` calls it only
    // on expressions holding a quantity, and none appears from entries
    // without one.
    if ctx.host.has_units()
        && bela_core::traverse::post_order(entries)
            .iter()
            .any(bela_core::ext::physics_heads::is_quantity)
    {
        return Ok(None);
    }
    for x in entries {
        if !native_simplify(ctx, x) {
            return Ok(None);
        }
    }
    Ok(Some(bela_core::build_simplify::SimplifyOpts {
        ratio: Some(ratio),
        inverse: *inverse,
        doit: *doit,
        rational,
        wider: bela_core::ext::simplify::for_user(),
    }))
}

/// Whether `simplify(x)` (default measure) is the engine's `simplify`
/// with no host call: the branches of `simplify` that defer to the host
/// are excluded, as are user classes and functions.
fn native_simplify(ctx: &Ctx<'_>, x: &Expr) -> bool {
    if x.needs_host() {
        return false;
    }
    match x.node() {
        Node::Compound(bela_core::ext::physics_heads::TRANSFER_FUNCTION_MATRIX, _) => {
            return false;
        }
        Node::Opaque(class, _) if class.name() == "AlgebraicNumber" => return false,
        _ => {}
    }
    let v = Value::Expr(x.clone());
    !ctx.host.is_explicit_matrix(&v)
        && !ctx.host.flag(&v, "is_MatrixExpr")
        && !ctx.host.defines(&v, "_eval_simplify")
}
