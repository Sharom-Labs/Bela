//! SV1 integer-helper transport; the solver engine owns dispatch and shapes.
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::object::iter;
use crate::{Ctx, Result, Value};
use bela_core::{Error, Expr, Node, Special};
use bela_solvers::diophantine::{Coeffs, Limit, pell};
use bela_solvers::prelude::*;
use bela_solvers::slim_sv1_diophantine as engine;
use bela_solvers::slim_sv1_diophantine::Output;

fn value(output: Output) -> Value {
    match output {
        Output::None => Value::None,
        Output::Bool(b) => Value::Bool(b),
        Output::Int(n) => Value::Int(n.into()),
        Output::Expr(e) => Value::Expr(e),
        Output::Tuple(xs) => Value::Tuple(xs.into_iter().map(value).collect()),
        Output::List(xs) => Value::List(xs.into_iter().map(value).collect()),
        Output::Set(xs) => Value::Set(xs.into_iter().map(value).collect()),
    }
}

pub static SV1_DIOPHANTINE_INTEGER: Op = Op::function(
    "slim_sv1_diophantine_integer", "sympy_bela._runtime.slim_sv1_diophantine_integer",
    &[pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "op")?;
        let args = a.varargs.iter().map(|v| c.index_big(v, "args")).collect::<crate::Result<Vec<_>>>()?;
        // As before, these finite helpers retain the GIL. Lazy power/PQa
        // iterators keep their existing independent engine-owned state.
        Ok(value(bela_solvers::slim_sv1_diophantine::integer(&name, &args)?))
    },
);
pub fn limit(c: &Ctx<'_>, value: &Value) -> Result<Limit> {
    if value.is_none() { return Ok(Limit::Default); }
    if let Ok(integer) = c.index_big(value, "limit") { return Ok(Limit::Finite(integer)); }
    match c.convert(value)?.node() {
        Node::Special(Special::Infinity) => Ok(Limit::Infinite),
        _ => Err(Error::InvalidArgument("limit must be an integer or oo".into()).into()),
    }
}
fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    iter::items(c, v)?.iter().map(|e| c.convert(e)).collect()
}
pub static SV1_DIOPHANTINE_TUPLE: Op = Op::function(
    "slim_sv1_diophantine_tuple", "sympy_bela._runtime.slim_sv1_diophantine_tuple",
    &[pos("op", Ty::Str), pos("eq", Ty::Basic), opt("param", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "op")?;
        let (eq, parameter) = (a.expr(c, 1)?, a.opt_expr(c, 2)?);
        Ok(c.detached(|| engine::tuple_solution(c.core, &name, &eq, parameter.as_ref()))?
            .map(|row| Value::List(row.into_iter().map(|e| e.map(Value::Expr).unwrap_or(Value::None)).collect()))
            .unwrap_or(Value::None))
    },
);
pub static SV1_DIOPHANTINE_SET: Op = Op::function(
    "slim_sv1_diophantine_set", "sympy_bela._runtime.slim_sv1_diophantine_set",
    &[pos("op", Ty::Str), pos("eq", Ty::Basic), opt("param", Ty::Any, Lit::None), opt("limit_", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "op")?;
        let (eq, parameter) = (a.expr(c, 1)?, a.opt_expr(c, 2)?);
        let limit = limit(c, &a.value(3))?;
        Ok(c.detached(|| engine::set_solution(c.core, &name, &eq, parameter.as_ref(), limit))?
            .map(|rows| Value::List(rows.into_iter().map(|row| Value::List(row.into_iter().map(Value::Expr).collect())).collect()))
            .unwrap_or(Value::None))
    },
);
pub static SV1_DIOPHANTINE_DN: Op = Op::function(
    "slim_sv1_diophantine_dn", "sympy_bela._runtime.slim_sv1_diophantine_dn",
    &[pos("d", Ty::Any), pos("n", Ty::Any), pos("t", Ty::Basic), pos("bf", Ty::Truthy)], Ty::Any,
    |c, a| {
        let (d, n, t) = (c.index_big(&a.value(0), "d")?, c.index_big(&a.value(1), "n")?, a.expr(c, 2)?);
        let bf = c.host.strict_bool(&a.value(3), "bf")?;
        let solutions = c.detached(|| if bf { pell::diop_bf_dn(&d, &n) } else { pell::diop_dn(&d, &n) })?;
        Ok(Value::List(solutions.into_iter().map(|solution| {
            Ok(value(engine::pell_solution(c.core, solution, &t)?))
        }).collect::<Result<_>>()?))
    },
);
pub static SV1_DIOPHANTINE_IS_QUAD: Op = Op::function(
    "slim_sv1_diophantine_is_quad", "sympy_bela._runtime.slim_sv1_diophantine_is_quad",
    &[pos("var", Ty::Any), pos("coeff", Ty::Any), pos("u", Ty::Basic), pos("v", Ty::Basic)], Ty::Any,
    |c, a| {
        let variables = exprs(c, &a.value(0))?;
        let mut coeff = Vec::new();
        for pair in iter::items(c, &a.value(1))? {
            let pair = iter::items(c, &pair)?;
            if pair.len() != 2 { return Err(Error::Type("expected a coefficient pair".into()).into()); }
            coeff.push((c.convert(&pair[0])?, c.index_big(&pair[1], "coefficient")?));
        }
        let equation = engine::quadratic_equation(c.core, &variables, Coeffs(coeff))?;
        Ok(Value::Bool(c.core.is_solution_quad(&variables, &equation, &a.expr(c, 2)?, &a.expr(c, 3)?)?))
    },
);
crate::register_ops! {
    SV1_DIOPHANTINE_INTEGER, SV1_DIOPHANTINE_TUPLE, SV1_DIOPHANTINE_SET,
    SV1_DIOPHANTINE_DN, SV1_DIOPHANTINE_IS_QUAD,
}
