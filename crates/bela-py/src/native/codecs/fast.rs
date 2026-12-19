//! Cold owner-plan reader. Existing producers retain their legacy typed Fast
//! paths; a family installs this typed result before switching its producer.
use pyo3::prelude::*;
use bela_native::op::OwnerFastPlan;
use bela_native_integrals_support::{ManualEvalPlan, Rule};

#[derive(Clone, Copy)]
pub(super) struct PreparedManualEval {
    compute: fn(&bela_core::Context, &Rule) -> bela_core::Result<bela_core::Expr>,
}
impl PreparedManualEval {
    // Reserved for the owner binding's stored, typed plan, never an Any lookup
    // or a function-pointer cast on a mathematical invocation.
    #[allow(dead_code)]
    pub(super) fn evaluate(
        self,
        context: &bela_core::Context,
        rule: &Rule,
    ) -> bela_core::Result<bela_core::Expr> {
        (self.compute)(context, rule)
    }
}
#[derive(Clone, Copy)]
pub(super) enum Prepared {
    // Installation retains the typed manual-evaluation plan before its producer switches.
    ManualEval(#[allow(dead_code)] PreparedManualEval),
    FreeModule(bela_native_polys::ops::polys::agca::FreeModulePlan),
}
pub(super) fn prepare(plan: &'static OwnerFastPlan) -> PyResult<Prepared> {
    if let Some(typed) = plan.get::<ManualEvalPlan>() {
        return Ok(Prepared::ManualEval(PreparedManualEval {
            compute: typed.compute,
        }));
    }
    if let Some(typed) = plan.get::<bela_native_polys::ops::polys::agca::FreeModulePlan>() {
        return Ok(Prepared::FreeModule(*typed));
    }
    Err(pyo3::exceptions::PyRuntimeError::new_err(format!(
        "missing Python fast-plan codec {}",
        plan.key
    )))
}

/// Immutable, index-addressed installation result. A future owner binding
/// stores this typed value alongside its callable, not a registry key to look
/// up or Any to downcast on every invocation.
pub(super) fn prepared(index: usize) -> PyResult<Option<Prepared>> {
    use std::sync::OnceLock;
    static PLANS: OnceLock<Result<Box<[Option<Prepared>]>, String>> = OnceLock::new();
    let plans = PLANS.get_or_init(|| {
        bela_native::OPS
            .iter()
            .map(|op| match op.fast {
                Some(bela_native::Fast::Owner(plan)) => {
                    prepare(plan).map(Some).map_err(|error| error.to_string())
                }
                _ => Ok(None),
            })
            .collect()
    });
    match plans {
        Ok(plans) => Ok(plans[index]),
        Err(error) => Err(pyo3::exceptions::PyRuntimeError::new_err(error.clone())),
    }
}
