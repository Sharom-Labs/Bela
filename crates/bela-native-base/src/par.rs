//! Parallel regions of the shared operations (`docs/design/parallelism.md`,
//! experimental; off unless the pool's size is above 1).
//!
//! An operation runs a region only over items whose whole computation is
//! the engine's (no host call on the way): it decides that on the calling
//! thread with the host's answers, then hands the items to
//! [`bela_core::par::map_exprs`], which keeps the serial loop's results,
//! errors and Dummy numbering.

use bela_core::Expr;

use crate::context::Ctx;
use crate::error::Result;
use crate::value::Value;

/// Register this crate's thread state with the pool: a lazy sequence's
/// host can't leave its thread.
fn register() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        bela_core::par::register();
        bela_core::par::register_runtime_state("bela-native", capture, || {});
    });
}

struct NoState;

impl bela_core::par::Captured for NoState {
    fn install(&self) -> Box<dyn std::any::Any> {
        Box::new(())
    }
}

fn capture() -> Option<Box<dyn bela_core::par::Captured>> {
    (!crate::iter_host::installed())
        .then(|| Box::new(NoState) as Box<dyn bela_core::par::Captured>)
}

/// Prepare generic runtime thread state before entering a worker region.
pub fn prepare_workers() {
    register();
}

pub fn simplify_entries(
    ctx: &Ctx<'_>,
    entries: &[Expr],
    ratio: &Value,
    rational: &Value,
    inverse: &Value,
    doit: &Value,
) -> Result<Option<Vec<Expr>>> {
    let value = crate::owner::query(
        ctx,
        "matrix.parallel.simplify",
        &Value::List(entries.iter().cloned().map(Value::Expr).collect()),
        &[
            ratio.clone(),
            rational.clone(),
            inverse.clone(),
            doit.clone(),
        ],
    )?;
    match value {
        Value::None => Ok(None),
        Value::List(values) => Ok(Some(
            values
                .into_iter()
                .map(|value| {
                    let Value::Expr(expression) = value else {
                        unreachable!("entry image transport")
                    };
                    expression
                })
                .collect(),
        )),
        _ => unreachable!("entry images transport"),
    }
}
