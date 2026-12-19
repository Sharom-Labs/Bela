//! CB1 dict-backed Cycle construction and formatting helpers.
use crate::{Ctx, Result, Value};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::combinatorics::support as s;
use super::{slim_cb1_classes as classes, slim_cb1_support as t};
use bela_combinatorics::perm::{cycle::Cycle, forms};
fn points(c: &Ctx<'_>, args: &Value) -> Result<Vec<i64>> {
    c.host.tuple_items(args)?.iter().map(|v| {
        let f = c.host.module_value("sympy.ntheory._util", "as_int", Value::Builtin("as_int"))?;
        t::i64_(c, &c.call_value(&f, vec![v.clone()])?)
    }).collect()
}
fn entries(cycle: Cycle) -> Value {
    Value::List(cycle.entries.into_iter().map(|(k, v)| Value::Tuple(vec![s::int(k), s::int(v)])).collect())
}
pub static ENTRIES: Op = Op::function(
    "comb_cycle_entries", "sympy_bela.ext._slim_cb1.comb_cycle_entries", &[pos("args", Ty::Any)], Ty::Any,
    |c, a| {
        let args = c.host.tuple_items(&a.value(0))?;
        if args.is_empty() { return Ok(Value::List(Vec::new())); }
        if args.len() == 1 {
            if classes::is_perm(c, &args[0])? { return Ok(entries(Cycle::from_cyclic_form(&forms::cyclic_form(&classes::af(c, &args[0])?)))); }
            if classes::is_cycle(c, &args[0])? { return Ok(entries(classes::cycle(c, &args[0])?)); }
        }
        Ok(entries(Cycle::from_points(&points(c, &a.value(0))?).map_err(s::cerr)?))
    },
).borrow_objects();
pub static CALL: Op = Op::function(
    "comb_cycle_call", "sympy_bela.ext._slim_cb1.comb_cycle_call", &[pos("c", Ty::Any), pos("other", Ty::Any)], Ty::Any,
    |c, a| Ok(entries(classes::cycle(c, &a.value(0))?.then(&points(c, &a.value(1))?).map_err(s::cerr)?)),
).borrow_objects();
pub static LIST: Op = Op::function(
    "comb_cycle_list", "sympy_bela.ext._slim_cb1.comb_cycle_list", &[pos("c", Ty::Any), opt("size", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let size = a.value(1);
        let size = if t::is_none(c, &size) { None } else { Some(t::i64_(c, &size)?) };
        Ok(s::ints(&classes::cycle(c, &a.value(0))?.list(size).map_err(s::cerr)?))
    },
).borrow_objects();
pub static REPR: Op = Op::function(
    "comb_cycle_repr", "sympy_bela.ext._slim_cb1.comb_cycle_repr", &[pos("c", Ty::Any), pos("str_form", Ty::Truthy)], Ty::Any,
    |c, a| { let flag = t::bool_(c, &a.value(1))?; Ok(Value::str(&classes::cycle(c, &a.value(0))?.repr(flag))) },
).borrow_objects();
crate::register_ops! { ENTRIES, CALL, LIST, REPR, }
