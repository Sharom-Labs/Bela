//! SV1: the remaining inequality binding entry points, shared by Python and C.
//! Set algorithms remain in the frozen kernel; this module only binds values.
use crate::Value;
use crate::op::{Lit, Op, Ty, opt, pos};
#[allow(unused_imports)]
use bela_sets::prelude::*;

pub static SOLVE_INEQUALITY: Op = Op::function(
    "_solve_inequality",
    "sympy.solvers.inequalities._solve_inequality",
    &[
        pos("ie", Ty::Expr),
        pos("s", Ty::Expr),
        opt("linear", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    |ctx, args| {
        let ie = args.expr(ctx, 0)?;
        let symbol = args.expr(ctx, 1)?;
        let linear = ctx.truthy(&args.value(2))?;
        Ok(Value::Expr(ctx.detached(|| {
            ctx.core.solve_inequality_(&ie, &symbol, linear)
        })?))
    },
);

pub static INEQ_PT: Op = Op::function(
    "slim_sv1_ineq_pt",
    "sympy_bela._runtime.slim_sv1_ineq_pt",
    &[pos("start", Ty::Expr), pos("end", Ty::Expr)],
    Ty::Expr,
    |ctx, args| {
        let start = args.expr(ctx, 0)?;
        let end = args.expr(ctx, 1)?;
        // The old _ineq_pt binding deliberately did not release the GIL.
        Ok(Value::Expr(ctx.core.ineq_pt(&start, &end)?))
    },
);

crate::register_ops! { SOLVE_INEQUALITY, INEQ_PT, }
