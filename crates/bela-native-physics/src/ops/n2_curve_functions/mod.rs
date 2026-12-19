//! Physics-owned canonical function heads. The process-wide OnceLock and
//! callbacks moved unchanged from runtime; no per-context head recreation.
use crate::registry::{FunctionProvider, RuntimeExtensions};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    power_result_none: &[pow_is_none],
    // prep-N14: control owns this policy, not native-simplify.
    simplify_receivers: &[bela_physics::control::head::TRANSFER_FUNCTION_MATRIX],
    function_providers: &[FunctionProvider {
        key: "physics.biomechanics.curves",
        lookup: known,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
use std::sync::OnceLock;
use bela_core::function::{FunctionDef, FunctionHead, Inverse};
use bela_core::raw::FunctionRef;
use bela_core::{Context, Expr};
use bela_physics::biomechanics::Curve;
#[allow(unused_imports)]
use bela_physics::prelude::*;

struct CurveDefinition(Curve);
impl FunctionDef for CurveDefinition {
    fn is_native(&self) -> bool {
        true
    }

    fn fdiff(&self, ctx: &Context, args: &[Expr], i: usize) -> Option<Expr> {
        ctx.biomechanics_curve_fdiff(self.0, args, i + 1)
    }
    fn evalf(&self, e: &Expr, prec: u32) -> Option<Expr> {
        let c = e.context();
        let formula = c.biomechanics_curve_doit(self.0, e.args(), false);
        c.eval_evalf_at(&formula, prec.into())
    }
    fn inverse_class(&self, _e: &Expr) -> Option<Inverse> {
        let curve = inverse(self.0)?;
        let FunctionRef::Head(head) = known(curve.name())? else {
            return None;
        };
        Some(Inverse::Head(head))
    }
}
pub fn inverse(curve: Curve) -> Option<Curve> {
    Some(match curve {
        Curve::TendonForceLength => Curve::TendonForceLengthInverse,
        Curve::TendonForceLengthInverse => Curve::TendonForceLength,
        Curve::FiberForceLengthPassive => Curve::FiberForceLengthPassiveInverse,
        Curve::FiberForceLengthPassiveInverse => Curve::FiberForceLengthPassive,
        Curve::FiberForceVelocity => Curve::FiberForceVelocityInverse,
        Curve::FiberForceVelocityInverse => Curve::FiberForceVelocity,
        Curve::FiberForceLengthActive => return None,
    })
}
/// A finite catalogue of native classes, never an undefined function made
/// from a matching name. The head owns its default mathematics in Rust.
pub fn known(name: &str) -> Option<FunctionRef> {
    static CURVES: OnceLock<Vec<(Curve, FunctionHead)>> = OnceLock::new();
    CURVES
        .get_or_init(|| {
            Curve::ALL
                .into_iter()
                .map(|curve| {
                    let head = FunctionHead::new(
                        curve.name(),
                        Some(&[curve.nargs()]),
                        &[],
                        Box::new(CurveDefinition(curve)),
                    )
                    .expect("native curve assumptions");
                    (curve, head)
                })
                .collect()
        })
        .iter()
        .find(|(curve, _)| curve.name() == name)
        .map(|(_, head)| FunctionRef::Head(head.clone()))
}

// prep-N14: quantum owns its existing power postprocessor marker.
/// Whether a quantum postprocessor turned the power into `None` (its
/// marker error, raised or deferred by the evaluated power).
pub fn pow_is_none(r: &bela_core::Result<bela_core::Expr>, a: &bela_core::Expr, b: &bela_core::Expr) -> bool {
    use bela_physics::quantum::transforms::POW_IS_NONE;
    use bela_physics::quantum::transforms::postprocesses_pow;
    if !(postprocesses_pow(a) || postprocesses_pow(b)) {
        return false;
    }
    match r {
        Err(bela_core::Error::Type(m)) => m == POW_IS_NONE,
        Ok(_) => match bela_core::take_deferred_error() {
            Some(bela_core::Error::Type(m)) if m == POW_IS_NONE => true,
            Some(e) => {
                bela_core::defer_error(e);
                false
            }
            None => false,
        },
        Err(_) => false,
    }
}
