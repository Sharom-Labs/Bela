//! Library/distribution failure policy, separate from optional backend imports.
use crate::op::pos;
use crate::{Ctx, NativeError, Op, Result, Ty, Value};
use bela_core::Expr;
use bela_stats::{SampleLib, StatsClass, class_of};

pub fn supported(library: &str) -> bool {
    SampleLib::from_name(library).is_some()
}
pub fn import_error(library: &str) -> NativeError {
    bela_core::Error::InvalidArgument(format!("Failed to import {library}")).into()
}
pub fn library_error(library: &str) -> NativeError {
    bela_core::Error::NotImplemented(format!("Sampling from {library} is not supported yet."))
        .into()
}
pub fn distribution_error(
    c: &Ctx<'_>,
    expression: &Expr,
    distribution: &Value,
    library: &str,
) -> NativeError {
    let class = class_of(expression);
    let name = if class
        .is_some_and(|class| class.is_joint_distribution() || class.is_matrix_distribution())
    {
        class.map_or("Distribution", StatsClass::name).to_string()
    } else {
        // The source deliberately suppresses a failing univariate __str__.
        c.host.to_str(distribution).unwrap_or_default()
    };
    bela_core::Error::NotImplemented(format!(
        "Sampling for {name} is not currently implemented from {library}"
    ))
    .into()
}

pub static SAMPLING_ERROR: Op = Op::function(
    "_st1_sampling_error",
    "sympy_bela._runtime._st1_sampling_error",
    &[
        pos("reason", Ty::Str),
        pos("distribution", Ty::Any),
        pos("library", Ty::Str),
    ],
    Ty::Any,
    |c, a| -> Result<Value> {
        let reason = c.string(&a.value(0), "reason")?;
        let library = c.string(&a.value(2), "library")?;
        Err(match reason.as_str() {
            "import" => import_error(&library),
            "library" => library_error(&library),
            "distribution" => distribution_error(c, &a.basic(c, 1)?, &a.value(1), &library),
            _ => bela_core::Error::InvalidArgument(format!("no sampling failure {reason}")).into(),
        })
    },
)
.borrow_objects();
crate::register_ops! { SAMPLING_ERROR }
