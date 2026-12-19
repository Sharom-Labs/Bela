//! SV1: solver helper transport shared by both adapters.
use crate::object::iter;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_solvers::prelude::*;

fn exprs(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    iter::items(c, value)?.iter().map(|v| c.convert(v)).collect()
}
fn list(values: Vec<Expr>) -> Value {
    Value::List(values.into_iter().map(Value::Expr).collect())
}
fn pair((a, b): (Expr, Expr)) -> Value {
    Value::Tuple(vec![Value::Expr(a), Value::Expr(b)])
}

pub static SV1_PAIR: Op = Op::function(
    "slim_sv1_solveset_pair", "sympy_bela._runtime.slim_sv1_solveset_pair",
    &[pos("op", Ty::Str), pos("a", Ty::Basic), pos("b", Ty::Basic), pos("x", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let (x, y, s) = (a.expr(c, 1)?, a.expr(c, 2)?, a.expr(c, 3)?);
        Ok(pair(c.detached(|| bela_solvers::slim_sv1::pair(c.core, &op, &x, &y, &s))?))
    },
);
pub static SV1_SET: Op = Op::function(
    "slim_sv1_solveset_set", "sympy_bela._runtime.slim_sv1_solveset_set",
    &[pos("op", Ty::Str), pos("args", Ty::Any)], Ty::Expr,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let args = exprs(c, &a.value(1))?;
        Ok(Value::Expr(c.detached(|| bela_solvers::slim_sv1::set(c.core, &op, &args))?))
    },
);
pub static SV1_PRED: Op = Op::function(
    "slim_sv1_solveset_pred", "sympy_bela._runtime.slim_sv1_solveset_pred",
    &[pos("op", Ty::Str), pos("f", Ty::Basic), pos("symbol", Ty::Basic)], Ty::Any,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let (f, symbol) = (a.expr(c, 1)?, a.expr(c, 2)?);
        Ok(Value::Bool(bela_solvers::slim_sv1::predicate(c.core, &op, &f, &symbol)?))
    },
);
pub static SV1_FINITE: Op = Op::function(
    "slim_sv1_is_finite_with_finite_vars", "sympy_bela._runtime.slim_sv1_is_finite_with_finite_vars",
    &[pos("f", Ty::Basic), pos("domain", Ty::Basic)], Ty::Any,
    |c, a| {
        let (f, domain) = (a.expr(c, 0)?, a.expr(c, 1)?);
        Ok(c.core.is_finite_with_finite_vars_pub(&f, &domain)?
            .map(Value::Bool).unwrap_or(Value::None))
    },
);
pub static SV1_FACTORS: Op = Op::function(
    "slim_sv1_term_factors", "sympy_bela._runtime.slim_sv1_term_factors",
    &[pos("f", Ty::Basic)], Ty::Any,
    |c, a| Ok(list(c.core.term_factors_pub(&a.expr(c, 0)?))),
);
pub static SV1_MODULAR: Op = Op::function(
    "slim_sv1_invert_modular", "sympy_bela._runtime.slim_sv1_invert_modular",
    &[pos("modterm", Ty::Basic), pos("rhs", Ty::Basic), pos("n", Ty::Basic), pos("symbol", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let (m, r, n, s) = (a.expr(c, 0)?, a.expr(c, 1)?, a.expr(c, 2)?, a.expr(c, 3)?);
        Ok(pair(c.detached(|| c.core.invert_modular(&m, &r, &n, &s))?))
    },
);
pub static SV1_MULTI: Op = Op::function(
    "slim_sv1_solveset_multi", "sympy_bela._runtime.slim_sv1_solveset_multi",
    &[pos("eqs", Ty::Any), pos("syms", Ty::Any), pos("domains", Ty::Any)], Ty::Any,
    |c, a| {
        let (e, s, d) = (exprs(c, &a.value(0))?, exprs(c, &a.value(1))?, exprs(c, &a.value(2))?);
        Ok(c.detached(|| c.core.solveset_multi(&e, &s, &d))?
            .map(Value::Expr).unwrap_or(Value::None))
    },
);
pub static SV1_LINEAR_DICT: Op = Op::function(
    "slim_sv1_linear_eq_to_dict", "sympy_bela._runtime.slim_sv1_linear_eq_to_dict",
    &[pos("eqs", Ty::Any), pos("syms", Ty::Any)], Ty::Any,
    |c, a| {
        let (e, s) = (exprs(c, &a.value(0))?, exprs(c, &a.value(1))?);
        let rows = c.detached(|| c.core.linear_eq_to_dict(&e, &s))?;
        Ok(Value::List(rows.into_iter().map(|(constant, terms)| {
            Value::Tuple(vec![Value::Expr(constant),
                Value::List(terms.into_iter().map(pair).collect())])
        }).collect()))
    },
);
pub static SV1_LINSOLVE: Op = Op::function(
    "slim_sv1_linsolve", "sympy_bela._runtime.slim_sv1_linsolve",
    &[pos("eqs", Ty::Any), pos("syms", Ty::Any)], Ty::Any,
    |c, a| {
        let (e, s) = (exprs(c, &a.value(0))?, exprs(c, &a.value(1))?);
        Ok(c.detached(|| c.core.linsolve_eqs(&e, &s))?.map(list).unwrap_or(Value::None))
    },
);
pub static SV1_SUBSTITUTION: Op = Op::function(
    "slim_sv1_substitution", "sympy_bela._runtime.slim_sv1_substitution",
    &[pos("system", Ty::Any), pos("syms", Ty::Any), pos("result", Ty::Any),
      pos("known", Ty::Any), pos("exclude", Ty::Any), opt("all_symbols", Ty::Any, Lit::None)],
    Ty::Expr,
    |c, a| {
        // Retain the old binding's conversion order, before entering a detached region.
        let (system, syms, known, exclude) = (
            exprs(c, &a.value(0))?, exprs(c, &a.value(1))?,
            exprs(c, &a.value(3))?, exprs(c, &a.value(4))?,
        );
        let all = if a.value(5).is_none() { None } else { Some(exprs(c, &a.value(5))?) };
        let mut results = Vec::new();
        for row in iter::items(c, &a.value(2))? {
            let mut solution = Vec::new();
            for entry in iter::items(c, &row)? {
                let values = iter::items(c, &entry)?;
                if values.len() != 2 {
                    return Err(Error::InvalidArgument("expected a solution pair".into()).into());
                }
                solution.push((c.convert(&values[0])?, c.convert(&values[1])?));
            }
            results.push(solution);
        }
        Ok(Value::Expr(c.detached(|| c.core.substitution(
            &system, &syms, results, &known, &exclude, all.as_deref(),
        ))?))
    },
);

crate::register_ops! {
    SV1_PAIR, SV1_SET, SV1_PRED, SV1_FINITE, SV1_FACTORS, SV1_MODULAR,
    SV1_MULTI, SV1_LINEAR_DICT, SV1_LINSOLVE, SV1_SUBSTITUTION,
}
