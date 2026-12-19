//! SV1: private solve helpers, including ordered flag coercion.
use crate::object::iter;
use crate::op::{Op, Ty, pos};
use crate::{Items, Value};
use bela_core::Error;
use bela_solvers::prelude::*;

pub static SV1_SOLVE_INVERT: Op = Op::function(
    "slim_sv1_solve_invert", "sympy_bela._runtime.slim_sv1_solve_invert",
    &[pos("eq", Ty::Basic), pos("syms", Ty::Any)], Ty::Any,
    |c, a| {
        let eq = a.expr(c, 0)?;
        let syms = iter::items(c, &a.value(1))?.iter()
            .map(|v| c.convert(v)).collect::<crate::Result<Vec<_>>>()?;
        let (rhs, lhs) = c.detached(|| c.core.solve_invert_pub(&eq, &syms))?;
        Ok(Value::Tuple(vec![Value::Expr(rhs), Value::Expr(lhs)]))
    },
);
pub static SV1_SOLVE_TSOLVE: Op = Op::function(
    "slim_sv1_solve_tsolve", "sympy_bela._runtime.slim_sv1_solve_tsolve",
    &[pos("eq", Ty::Basic), pos("symbol", Ty::Basic), pos("flags", Ty::Any)], Ty::Any,
    |c, a| {
        let (eq, symbol) = (a.expr(c, 0)?, a.expr(c, 1)?);
        let Some(Items::Mapping(items)) = c.items(&a.value(2))? else {
            return Err(Error::Type("flags must be a dict".into()).into());
        };
        let mut flags = Vec::new();
        let mut exclude = None;
        for (key, value) in items {
            if let Some(key) = c.string_value(&key) {
                if key == "exclude" {
                    exclude = Some(value);
                } else {
                    flags.push((key.to_string(), value));
                }
            }
        }
        // The common parser preserves the old dict/set/check/... truth-call
        // order and cubics -> quartics -> quintics defaults. The private
        // helper's exclude is stricter than public solve's: even None must
        // be iterated, and an expression is not promoted to a one-item list.
        let mut options = crate::ops::solvers::solve_flags(c, &flags)?;
        if let Some(exclude) = exclude {
            options.exclude = iter::items(c, &exclude)?.iter()
                .map(|v| c.convert(v)).collect::<crate::Result<Vec<_>>>()?;
        }
        Ok(c.detached(|| c.core.solve_tsolve_pub(&eq, &symbol, &options))?
            .map(|roots| Value::List(roots.into_iter().map(Value::Expr).collect()))
            .unwrap_or(Value::None))
    },
);
crate::register_ops! { SV1_SOLVE_INVERT, SV1_SOLVE_TSOLVE }
