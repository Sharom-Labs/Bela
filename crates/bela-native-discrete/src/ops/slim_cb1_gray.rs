//! CB1 Gray-code state, caching and traversal shared by both adapters.
use crate::{Ctx, Result, Value, shared::Shared};
use crate::object::poisoned;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::combinatorics::support as s;
use super::slim_cb1_support as t;
use bela_combinatorics::slim_cb1_gray::{State as EngineState, Traversal};

pub struct State { engine: EngineState, rank_value: Option<Value> }
pub type Handle = Shared<State>;
pub struct Iter { state: Handle, traversal: Traversal }
pub type IterHandle = Shared<Iter>;
static STATE_PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols { name: "slim_cb1_gray", ..crate::protocols::Protocols::EMPTY };
static ITER_PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols { name: "slim_cb1_gray_iter", ..crate::protocols::Protocols::EMPTY };

pub fn new(c: &Ctx<'_>, n: usize, start: Option<String>, rank: &Value) -> Result<Handle> {
    let rank_value = if start.is_some() || t::is_none(c, rank) { None } else { Some(rank.clone()) };
    let numeric = rank_value.as_ref().map(|v| t::bigint(c, v)).transpose()?;
    let engine = EngineState::new(n, start, numeric).map_err(s::cerr)?;
    Ok(Shared::with_protocols("_GrayState", &STATE_PROTOCOLS, State { engine, rank_value }))
}
pub fn query(state: &Handle, name: &str) -> Result<Value> {
    let mut state = state.lock().map_err(poisoned)?;
    Ok(match name {
        "current" => Value::str(&state.engine.code()),
        "rank" => {
            if state.rank_value.is_none() { state.rank_value = Some(s::big(state.engine.rank().map_err(s::cerr)?)); }
            state.rank_value.clone().unwrap()
        }
        "skip" => { state.engine.skip(); Value::None }
        _ => return Err(s::type_error("unknown GrayCode state field")),
    })
}
pub fn iterator(c: &Ctx<'_>, state: Handle, start: Option<String>, rank: &Value) -> Result<IterHandle> {
    let rank = if t::is_none(c, rank) { None } else { Some(t::bigint(c, rank)?) };
    Ok(Shared::with_protocols("_GrayIter", &ITER_PROTOCOLS, Iter { state, traversal: Traversal::new(start, rank) }))
}
pub fn next(iterator: &IterHandle) -> Result<Option<String>> {
    let mut it = iterator.lock().map_err(poisoned)?;
    let state = it.state.clone();
    let mut state = state.lock().map_err(poisoned)?;
    it.traversal.next(&mut state.engine).map_err(s::cerr)
}
fn state(c: &Ctx<'_>, value: Value) -> Result<Handle> {
    c.host.shared_object(&value)?.and_then(|object| object.typed::<State>())
        .ok_or_else(|| s::type_error("expected GrayCode state"))
}
fn start(c: &Ctx<'_>, value: Value) -> Result<Option<String>> {
    if t::is_none(c, &value) { Ok(None) } else { c.string(&value, "start").map(Some) }
}
pub static NEW: Op = Op::function(
    "_slim_cb1_gray_new", "sympy_bela.ext._slim_cb1._slim_cb1_gray_new",
    &[pos("n", Ty::Any), opt("start", Ty::Any, Lit::None), opt("rank", Ty::Any, Lit::None)], Ty::Any,
    |c, a| Ok(Value::Shared(new(c, t::usize_(c, &a.value(0))?, start(c, a.value(1))?, &a.value(2))?.object())),
).borrow_objects();
pub static QUERY: Op = Op::function(
    "_slim_cb1_gray_query", "sympy_bela.ext._slim_cb1._slim_cb1_gray_query",
    &[pos("state", Ty::Any), pos("name", Ty::Str)], Ty::Any,
    |c, a| query(&state(c, a.value(0))?, &c.string(&a.value(1), "name")?),
);
pub static ITER: Op = Op::function(
    "_slim_cb1_gray_iter", "sympy_bela.ext._slim_cb1._slim_cb1_gray_iter",
    &[pos("state", Ty::Any), opt("start", Ty::Any, Lit::None), opt("rank", Ty::Any, Lit::None)], Ty::Any,
    |c, a| Ok(Value::Shared(iterator(c, state(c, a.value(0))?, start(c, a.value(1))?, &a.value(2))?.object())),
);
pub static NEXT: Op = Op::function(
    "_slim_cb1_gray_next", "sympy_bela.ext._slim_cb1._slim_cb1_gray_next",
    &[pos("iterator", Ty::Any)], Ty::Any,
    |c, a| {
        let iterator = c.host.shared_object(&a.value(0))?.and_then(|object| object.typed::<Iter>())
            .ok_or_else(|| s::type_error("expected GrayCode iterator"))?;
        Ok(next(&iterator)?.map_or(Value::None, |s| Value::str(&s)))
    },
);
crate::register_ops! { NEW, QUERY, ITER, NEXT, }
