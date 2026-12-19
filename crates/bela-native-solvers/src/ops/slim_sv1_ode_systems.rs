//! SV1 ODE system classification transport, preserving the tagged wire format.
use crate::object::iter;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Expr;
use bela_ode::ode::systems::{self as sy, Val};

fn exprs(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    iter::items(c, value)?
        .iter()
        .map(|v| c.convert(v))
        .collect()
}
fn list(exprs: Vec<Expr>) -> Value {
    Value::List(exprs.into_iter().map(Value::Expr).collect())
}
fn val(value: Val) -> (&'static str, Value) {
    match value {
        Val::Expr(e) => ("e", Value::Expr(e)),
        Val::Bool(b) => ("b", Value::Bool(b)),
        Val::Int(i) => ("i", Value::int(i)),
        Val::Str(s) => ("s", Value::str(&s)),
        Val::Mat(m) => (
            "m",
            Value::Tuple(vec![
                Value::int_u64(m.rows as u64),
                Value::int_u64(m.cols as u64),
                list(m.data),
            ]),
        ),
        Val::Exprs(xs) => ("l", list(xs)),
        Val::Order(xs) => (
            "o",
            Value::List(
                xs.into_iter()
                    .map(|(e, k)| Value::Tuple(vec![Value::Expr(e), Value::int_u64(k as u64)]))
                    .collect(),
            ),
        ),
        Val::Systems(xs) => ("S", Value::List(xs.into_iter().map(list).collect())),
        Val::None => ("n", Value::None),
    }
}
pub static SV1_CLASSIFY_LINEAR_SYSTEM: Op = Op::function(
    "slim_sv1_classify_linear_system",
    "sympy_bela._runtime.slim_sv1_classify_linear_system",
    &[
        pos("eqs", Ty::Any),
        pos("funcs", Ty::Any),
        pos("t", Ty::Basic),
        pos("is_canon", Ty::Truthy),
    ],
    Ty::Any,
    |c, a| {
        let (eqs, funcs, t) = (
            exprs(c, &a.value(0))?,
            exprs(c, &a.value(1))?,
            a.expr(c, 2)?,
        );
        let is_canon = c.host.strict_bool(&a.value(3), "is_canon")?;
        Ok(
            c.detached(|| sy::classify_linear_system(c.core, &eqs, &funcs, &t, is_canon))?
                .map(|dict| {
                    Value::List(
                        dict.0
                            .into_iter()
                            .map(|(key, value)| {
                                let (tag, value) = val(value);
                                Value::Tuple(vec![Value::str(&key), Value::str(tag), value])
                            })
                            .collect(),
                    )
                })
                .unwrap_or(Value::None),
        )
    },
);
crate::register_ops! { SV1_CLASSIFY_LINEAR_SYSTEM }
