//! CB1 shared coset/rewriting record transports. No mathematical body is hosted.
use crate::{Ctx, Result, Value};
use crate::op::{Op, Ty, pos, varargs};
use crate::ops::combinatorics::support as s;
use super::slim_cb1_support as t;
use bela_combinatorics::{coset_table::CosetTable, rewriting::RewritingSystem};
fn coset(c: &Ctx<'_>, value: &Value) -> Result<crate::coset::State> {
    if let Some(s) = c.host.shared_object(value)? && let Some(state) = s.typed::<CosetTable>() { return Ok(state); }
    Err(s::type_error("expected coset table state"))
}
fn rewriting(c: &Ctx<'_>, value: &Value) -> Result<crate::rewriting::State> {
    if let Some(s) = c.host.shared_object(value)? && let Some(state) = s.typed::<RewritingSystem>() { return Ok(state); }
    Err(s::type_error("expected rewriting state"))
}
fn rw(c: &Ctx<'_>, state: crate::rewriting::State, name: &str, args: &[Value]) -> Result<Value> {
    let a = |i| t::arg(args, i);
    let first = if ["reduce", "add_rule", "reduce_using_automaton"].contains(&name) { Some(t::word(c, a(0)?)?) } else { None };
    let second = if name == "add_rule" { Some(t::word(c, a(1)?)?) }
        else if name == "reduce" { let ex = a(1)?; if t::is_none(c, ex) { None } else { Some(t::word(c, ex)?) } } else { None };
    let check = if name == "add_rule" { t::bool_(c, a(2)?)? } else { false };
    let limit = if name == "set_max" { Some(t::usize_(c, a(0)?)?) } else { None };
    // All callbacks/conversions above. Only engine values are allocated
    // under the guard; runtime reconstruction happens after returning.
    let result = (|| -> bela_combinatorics::Result<Value> {
        let mut rs = state.lock().map_err(|_| bela_combinatorics::Error::value("shared rewriting state poisoned"))?;
        Ok(match name {
            "is_confluent" => Value::Bool(rs.is_confluent()?),
            "_is_confluent" => rs.is_confluent.map_or(Value::None, Value::Bool),
            "set_max" => { rs.set_max(limit.expect("decoded limit")); Value::None }
            "maxeqns" => s::int(rs.maxeqns),
            "reduce" => t::out(&rs.reduce(first.as_ref().expect("decoded word"), second.as_ref())),
            "add_rule" => t::outs(&rs.add_rule(first.as_ref().expect("decoded word"), second.as_ref().expect("decoded word"), check)?),
            "reduce_using_automaton" => t::out(&rs.reduce_using_automaton(first.as_ref().expect("decoded word"))?),
            "rules" => Value::List(rs.rules.0.iter().map(|(k, v)| Value::Tuple(vec![t::out(k), t::out(v)])).collect()),
            _ => return Err(bela_combinatorics::Error::not_implemented(format!("RewritingSystem.{name}"))),
        })
    })();
    result.map_err(crate::rewriting::error)
}
pub static CT_NEW: Op = Op::function(
    "ct_new", "sympy_bela.ext._slim_cb1.ct_new", &[pos("ngens", Ty::Any), pos("relators", Ty::Any), pos("subgroup", Ty::Any), pos("limit", Ty::Any)], Ty::Any,
    |c, a| Ok(Value::Shared(crate::coset::new(t::usize_(c, &a.value(0))?, &a.value(1), &a.value(2), t::usize_(c, &a.value(3))?)?.object())),
);
pub static CT: Op = Op::function(
    "ct", "sympy_bela.ext._slim_cb1.ct", &[pos("st", Ty::Any), pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any,
    |c, a| crate::coset::legacy(&coset(c, &a.value(0))?, &c.string(&a.value(1), "op")?, &a.varargs),
);
pub static RW_NEW: Op = Op::function(
    "rw_new", "sympy_bela.ext._slim_cb1.rw_new", &[pos("rank", Ty::Any), pos("relators", Ty::Any)], Ty::Any,
    |c, a| { let rank = t::usize_(c, &a.value(0))?; let words = t::words(c, &a.value(1))?; Ok(Value::Shared(crate::rewriting::new(rank, &words)?.object())) },
);
pub static RW: Op = Op::function(
    "rw", "sympy_bela.ext._slim_cb1.rw", &[pos("st", Ty::Any), pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any,
    |c, a| rw(c, rewriting(c, &a.value(0))?, &c.string(&a.value(1), "op")?, &a.varargs),
);
crate::register_ops! { CT_NEW, CT, RW_NEW, RW, }
