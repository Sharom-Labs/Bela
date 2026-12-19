//! SV1 LP transports and source exception classes.
use crate::object::iter;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, NativeError, Result, Value};
use bela_core::{Error, Expr};
use bela_solvers::prelude::*;

fn exprs(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    iter::items(c, value)?.iter().map(|v| c.convert(v)).collect()
}
fn list(xs: Vec<Expr>) -> Value { Value::List(xs.into_iter().map(Value::Expr).collect()) }
fn lp_error(error: Error) -> NativeError {
    if let Error::InvalidArgument(message) = &error {
        for class in ["UnboundedLPError", "InfeasibleLPError"] {
            if let Some(message) = message.strip_prefix(class).and_then(|m| m.strip_prefix(": ")) {
                return NativeError::Raised {
                    module: "sympy.solvers.simplex", class,
                    args: vec![Value::str(message)], message: message.into(),
                };
            }
        }
    }
    error.into()
}

pub static SV1_LP: Op = Op::function(
    "slim_sv1_lp", "sympy_bela._runtime.slim_sv1_lp",
    &[pos("min_max", Ty::Str), pos("f", Ty::Basic), pos("constr", Ty::Any)], Ty::Any,
    |c, a| {
        let direction = c.string(&a.value(0), "min_max")?;
        let (f, constraints) = (a.expr(c, 1)?, exprs(c, &a.value(2))?);
        let (optimum, point) = c.detached(|| c.core.lp(&direction, &f, &constraints)).map_err(lp_error)?;
        Ok(Value::Tuple(vec![Value::Expr(optimum), Value::List(point.into_iter().map(|(k, v)| {
            Value::Tuple(vec![Value::Expr(k), Value::Expr(v)])
        }).collect())]))
    },
);
pub static SV1_PRIMAL_DUAL: Op = Op::function(
    "slim_sv1_primal_dual", "sympy_bela._runtime.slim_sv1_primal_dual",
    &[pos("a", Ty::Any), pos("b", Ty::Any), pos("c", Ty::Any), pos("d", Ty::Basic), pos("factor", Ty::Truthy)],
    Ty::Any,
    |c, a| {
        let rows = iter::items(c, &a.value(0))?.iter().map(|row| exprs(c, row)).collect::<Result<Vec<_>>>()?;
        let (b, costs, d) = (exprs(c, &a.value(1))?, exprs(c, &a.value(2))?, a.expr(c, 3)?);
        let factor = c.host.strict_bool(&a.value(4), "factor")?;
        let ((f, x), (g, y)) = c.detached(|| c.core.primal_dual(&rows, &b, &costs, &d, factor))?;
        Ok(Value::Tuple(vec![Value::Tuple(vec![Value::Expr(f), list(x)]),
            Value::Tuple(vec![Value::Expr(g), list(y)])]))
    },
);
crate::register_ops! { SV1_LP, SV1_PRIMAL_DUAL }
