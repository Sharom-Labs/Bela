//! SV1 ordinal dispatch and Python bool/SymPy Boolean distinctions.
use crate::object::iter;
use crate::op::{Op, Ty, pos};
use crate::{Result, Value};
use bela_core::Error;
use bela_sets::ordinals::OrdinalOp;
use bela_sets::prelude::OrdinalsContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

pub static SV1_ORDINAL_NEW: Op = Op::function(
    "slim_sv1_ordinal_new",
    "sympy_bela._runtime.slim_sv1_ordinal_new",
    &[pos("what", Ty::Str), pos("args", Ty::Any)],
    Ty::Expr,
    |c, a| {
        let name = c.string(&a.value(0), "what")?;
        let args = iter::items(c, &a.value(1))?
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(match name.as_str() {
            "ord0" => c.core.ord0(),
            "omega" => c.core.omega(),
            "Ordinal" => c.core.ordinal_new(args)?,
            "OmegaPower" => c.core.omega_power(&args[0], &args[1])?,
            "convert" => c.core.ordinal_convert(&args[0])?,
            _ => return Err(Error::InvalidArgument(format!("unknown ordinal {name}")).into()),
        }))
    },
);
pub static SV1_ORDINAL_CMP: Op = Op::function(
    "slim_sv1_ordinal_cmp",
    "sympy_bela._runtime.slim_sv1_ordinal_cmp",
    &[
        pos("op", Ty::Str),
        pos("a", Ty::Basic),
        pos("b", Ty::Basic),
        pos("omega_power", Ty::Truthy),
    ],
    Ty::Any,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let (x, y) = (a.expr(c, 1)?, a.expr(c, 2)?);
        let power = c.host.strict_bool(&a.value(3), "omega_power")?;
        let result = if power {
            match op.as_str() {
                "==" => c
                    .core
                    .as_omega_power(&y)
                    .map(|y| (c.core.omega_power_eq(&x, &y), false)),
                _ => c.core.omega_power_lt(&x, &y),
            }
        } else {
            c.core.ordinal_compare(&op, &x, &y)
        };
        Ok(match result {
            Ok((value, false)) => Value::Bool(value),
            Ok((value, true)) => Value::Expr(c.core.boolean(value)),
            Err(Error::Type(_) | Error::RelationalTruth(_)) => Value::None,
            Err(error) => return Err(error.into()),
        })
    },
);
pub static SV1_ORDINAL_ARITH: Op = Op::function(
    "slim_sv1_ordinal_arith",
    "sympy_bela._runtime.slim_sv1_ordinal_arith",
    &[
        pos("op", Ty::Str),
        pos("a", Ty::Basic),
        pos("b", Ty::Basic),
        pos("reflected", Ty::Truthy),
    ],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "op")?;
        let op = match name.as_str() {
            "add" => OrdinalOp::Add,
            "mul" => OrdinalOp::Mul,
            "pow" => OrdinalOp::Pow,
            _ => return Err(Error::InvalidArgument(format!("unknown operation {name}")).into()),
        };
        let (x, y) = (a.expr(c, 1)?, a.expr(c, 2)?);
        let reflected = c.host.strict_bool(&a.value(3), "reflected")?;
        Ok(
            bela_sets::slim_t1::ordinal_arithmetic(c.core, op, &x, &y, reflected)?
                .map(Value::Expr)
                .unwrap_or(Value::None),
        )
    },
);
crate::register_ops! { SV1_ORDINAL_NEW, SV1_ORDINAL_CMP, SV1_ORDINAL_ARITH }
