//! Scalar asymptotic and sum-factoring wrappers over existing shared kernels.
use crate::bind::{Args, bind};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Value};
use bela_core::Error;

fn aseries(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.value(1).is_none() {
        return Err(
            Error::Attribute("'NoneType' object has no attribute 'is_positive'".into()).into(),
        );
    }
    // Rebinding is deliberately shared; the wrapper has the same argument order.
    let op = &super::expr_methods::EXPR_ASERIES;
    let args = bind(
        op,
        (0..5).map(|i| a.value(i)).collect(),
        Vec::<(&str, Value)>::new(),
    )?;
    op.run(ctx, &args)
}
// prep-N14: keep the original mixed registration group and series wrapper.
pub use bela_native_simplify::ops::factor_sum::FACTOR_SUM;
pub static ASERIES: Op = Op::function(
    "aseries",
    "sympy.series.aseries.aseries",
    &[
        pos("expr", Ty::Any),
        opt("x", Ty::Any, Lit::None),
        opt("n", Ty::Int, Lit::Int(6)),
        opt("bound", Ty::Any, Lit::Int(0)),
        opt("hir", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    aseries,
);
