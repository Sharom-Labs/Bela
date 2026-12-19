//! SV1 predicate argument transport and recursive kind values.
use crate::object::iter;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};
use bela_core::{Expr, kind::Kind};
use bela_assumptions::slim_sv1_predicates as engine;

fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    iter::items(c, v)?.iter().map(|v| c.convert(v)).collect()
}
fn kind(k: &Kind) -> Value {
    match k {
        Kind::Number => Value::str("NumberKind"),
        Kind::Boolean => Value::str("BooleanKind"),
        Kind::Undefined => Value::str("UndefinedKind"),
        Kind::Matrix => Value::str("MatrixKind"),
        Kind::Ket => Value::str("KetKind"),
        Kind::Bra => Value::str("BraKind"),
        Kind::Operator => Value::str("OperatorKind"),
        Kind::Tuple(items) => Value::Tuple(vec![Value::str("TupleKind"), Value::List(items.iter().map(kind).collect())]),
        Kind::Set(item) => Value::Tuple(vec![Value::str("SetKind"), item.as_deref().map(kind).unwrap_or(Value::None)]),
    }
}
pub static SV1_APPLY_PREDICATE: Op = Op::function(
    "slim_sv1_apply_predicate", "sympy_bela._runtime.slim_sv1_apply_predicate",
    &[pos("p", Ty::Basic), pos("args", Ty::Any)], Ty::Expr,
    |c, a| Ok(Value::Expr(engine::apply(c.core, &a.expr(c, 0)?, &exprs(c, &a.value(1))?)?)),
);
pub static SV1_EVAL_ASK: Op = Op::function(
    "slim_sv1_eval_ask", "sympy_bela._runtime.slim_sv1_eval_ask",
    &[pos("applied", Ty::Basic), pos("assumptions", Ty::Basic), pos("global_", Ty::Any), opt("args", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let global = exprs(c, &a.value(2))?;
        let assumptions = a.expr(c, 1)?;
        let applied = a.expr(c, 0)?;
        let args = if a.value(3).is_none() { None } else { Some(exprs(c, &a.value(3))?) };
        Ok(engine::eval(c.core, &applied, &assumptions, &global, args.as_deref())?
            .map(Value::Bool).unwrap_or(Value::None))
    },
);
pub static SV1_KIND: Op = Op::function(
    "slim_sv1_kind", "sympy_bela._runtime.slim_sv1_kind",
    &[pos("e", Ty::Basic)], Ty::Any,
    |c, a| Ok(kind(&bela_core::kind::kind(&a.expr(c, 0)?))),
);
crate::register_ops! { SV1_APPLY_PREDICATE, SV1_EVAL_ASK, SV1_KIND }
