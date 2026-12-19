//! Lambda printing through the shared printer service and native core.
use crate::op::{pos, varkw};
use crate::{Op, Ty, Value, bind::Args, context::Ctx, error::Result};

pub const PRINTER: &str = "sympy.printing.lambdarepr.LambdaPrinter";

/// `LambdaPrinter(settings).doprint(expr)`, including live runtime customization.
pub static LAMBDAREPR: Op = Op::function(
    "lambdarepr",
    "sympy.printing.lambdarepr.lambdarepr",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Str,
    lambdarepr,
);

pub fn lambdarepr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    c.host.doprint(c.core, PRINTER, &a.varkw, &a.value(0), None)
}

crate::register_ops! { LAMBDAREPR, }
