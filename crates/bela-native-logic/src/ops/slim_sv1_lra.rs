//! SV1 LRA state and inspection, shared by the C and Python views.
use crate::object::iter;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::shared::Shared;
use crate::{Ctx, Result, Value};
use bela_core::Error;
use bela_logic::lra::{BigRational, Lr, LraError, Val};
use bela_logic::lra::preprocess::Preprocessed;
use bela_logic::prelude::*;

pub type State = Shared<Preprocessed>;
fn tuple(xs: Vec<Value>) -> Value { Value::Tuple(xs) }
fn rational(r: &BigRational) -> Value {
    tuple(vec![Value::Int(r.numer().clone().into()), Value::Int(r.denom().clone().into())])
}
fn lr(v: &Lr) -> Value {
    tuple(vec![match &v.v {
        Val::Fin(r) => rational(r),
        Val::PosInf => Value::Float(f64::INFINITY),
        Val::NegInf => Value::Float(f64::NEG_INFINITY),
    }, rational(&v.d)])
}
fn integers(xs: Vec<i64>) -> Value { Value::List(xs.into_iter().map(Value::int).collect()) }

/// The Python adapter wraps the handle without decoding it as a Python
/// object; C retains the same typed, engine-owned shared allocation.
pub fn from_encoded(c: &Ctx<'_>, encoding: &Value) -> Result<(Option<State>, Value, Value)> {
    let mut input = Vec::new();
    for item in iter::items(c, encoding)? {
        let item = iter::items(c, &item)?;
        if item.len() != 2 { return Err(Error::Type("expected an encoding pair".into()).into()); }
        input.push((c.convert(&item[0])?, c.index(&item[1], "literal")?));
    }
    match c.core.lra_from_encoded(&input) {
        Ok(mut p) => {
            let conflicts = Value::List(std::mem::take(&mut p.conflicts).into_iter().map(integers).collect());
            Ok((Some(Shared::new("slim_sv1_lra", p)), conflicts, Value::None))
        }
        Err(LraError::Unhandled(message)) => Ok((None, Value::List(vec![]), Value::str(&message))),
        Err(LraError::Other(error)) => Err(error.into()),
    }
}

fn column_value(p: &Preprocessed, index: usize) -> Value {
    let v = &p.solver.vars[index];
    tuple(vec![lr(&v.lower), lr(&v.upper), lr(&v.assign), tuple(vec![
        Value::Bool(v.lower_from_eq), Value::Bool(v.lower_from_neg),
        Value::Bool(v.upper_from_eq), Value::Bool(v.upper_from_neg),
    ])])
}
pub fn column(state: &State, index: usize) -> Value {
    column_value(&state.lock().unwrap_or_else(std::sync::PoisonError::into_inner), index)
}

pub fn access(state: &State, method: &str, index: i64) -> Result<Value> {
    let mut p = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    Ok(match method {
        "assert_lit" => p.solver.assert_lit(index).map(|(sat, conflict)| {
            tuple(vec![Value::Bool(sat), integers(conflict)])
        }).unwrap_or(Value::None),
        "check" => {
            let (sat, conflict) = p.solver.check();
            let result = if sat {
                Value::List(p.solver.vars.iter().enumerate().map(|(i, v)| {
                    tuple(vec![Value::int_u64(i as u64), lr(&v.assign)])
                }).collect())
            } else { integers(conflict) };
            tuple(vec![Value::Bool(sat), result])
        }
        "reset_bounds" => { p.solver.reset_bounds(); Value::None }
        "matrix" => Value::List(p.solver.a.iter().map(|row| {
            Value::List(row.iter().map(rational).collect())
        }).collect()),
        "boundaries" => Value::List(p.solver.enc_to_boundary.iter().map(|(e, b)| {
            tuple(vec![Value::int(*e), Value::int_u64(b.var as u64), rational(&b.bound),
                b.upper.map(Value::Bool).unwrap_or(Value::None), Value::Bool(b.equality), Value::Bool(b.strict)])
        }).collect()),
        "nonslack" => Value::List(p.nonslack.iter().cloned().map(Value::Expr).collect()),
        "slack_names" => Value::List(p.slack_names.iter().map(|name| Value::str(name)).collect()),
        "slack_sums" => Value::List(p.slack_sums.iter().cloned().map(Value::Expr).collect()),
        "state" => {
            let index = usize::try_from(index).map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
            column_value(&p, index)
        }
        _ => return Err(Error::InvalidArgument(format!("unknown LRA operation {method}")).into()),
    })
}

pub fn pivot(c: &Ctx<'_>, rows: &Value, i: usize, j: usize) -> Result<Value> {
    let rows = iter::items(c, rows)?.iter().map(|row| {
        iter::items(c, row)?.iter().map(|entry| {
            Ok(bela_logic::slim_sv1_lra::rational(&c.convert(entry)?)?)
        }).collect::<Result<Vec<_>>>()
    }).collect::<Result<Vec<_>>>()?;
    Ok(Value::List(bela_logic::slim_sv1_lra::pivot(c.core, &rows, i, j)?.into_iter()
        .map(|row| Value::List(row.into_iter().map(Value::Expr).collect())).collect()))
}

pub static SV1_LRA_FROM_ENCODED: Op = Op::function(
    "slim_sv1_lra_from_encoded", "sympy_bela._runtime.slim_sv1_lra_from_encoded",
    &[pos("encoding", Ty::Any)], Ty::Any,
    |c, a| {
        let (state, conflicts, error) = from_encoded(c, &a.value(0))?;
        Ok(tuple(vec![state.map(|state| Value::Shared(state.object())).unwrap_or(Value::None), conflicts, error]))
    },
);
pub static SV1_LRA_ACCESS: Op = Op::function(
    "slim_sv1_lra_access", "sympy_bela._runtime.slim_sv1_lra_access",
    &[pos("state", Ty::Any), pos("method", Ty::Str), opt("index", Ty::Int, Lit::Int(0))], Ty::Any,
    |c, a| {
        let object = c.host.shared_object(&a.value(0))?
            .ok_or_else(|| Error::Type("expected an LRA solver".into()))?;
        let state = object.typed::<Preprocessed>().ok_or_else(|| Error::Type("expected an LRA solver".into()))?;
        access(&state, &c.string(&a.value(1), "method")?, a.int(c, 2)?)
    },
);
pub static SV1_LRA_PIVOT: Op = Op::function(
    "slim_sv1_lra_pivot", "sympy_bela._runtime.slim_sv1_lra_pivot",
    &[pos("rows", Ty::Any), pos("i", Ty::Int), pos("j", Ty::Int)], Ty::Any,
    |c, a| {
        let index = |slot| -> Result<usize> { usize::try_from(a.int(c, slot)?).map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()).into()) };
        pivot(c, &a.value(0), index(1)?, index(2)?)
    },
);
crate::register_ops! { SV1_LRA_FROM_ENCODED, SV1_LRA_ACCESS, SV1_LRA_PIVOT }
