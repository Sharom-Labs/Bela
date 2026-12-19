//! CB1: Prufer state construction and queries shared by both adapters.
use crate::{Ctx, Result, Value, shared::Shared};
use crate::object::{iter, poisoned, slot};
use crate::op::{Op, Ty, pos};
use crate::ops::combinatorics::support::{self as s, cerr};
use bela_combinatorics::slim_cb1_prufer::{State, Tagged};

pub type Handle = Shared<State>;
static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "slim_cb1_prufer",
    ..crate::protocols::Protocols::EMPTY
};

pub fn new(c: &Ctx<'_>, input: &Value) -> Result<Handle> {
    let values = s::items(c, input)?;
    let is_tree = values.first().is_some_and(|first| {
        !matches!(first, Value::Str(_)) && iter::of(c, first).is_ok()
    });
    let state = if is_tree {
        if slot::len(c, &values[0])? == 0 {
            return Err(s::value_error("Prufer expects at least one edge in the tree."));
        }
        let tree = values.iter().map(|e| {
            s::items(c, e)?.iter().map(|v| s::py_i64(c, v)).collect::<Result<Vec<_>>>()
        }).collect::<Result<Vec<_>>>()?;
        State::from_tree(tree).map_err(cerr)?
    } else {
        State::from_sequence(values.iter().map(|v| s::py_i64(c, v)).collect::<Result<_>>()?)
    };
    Ok(Shared::with_protocols("_PruferState", &PROTOCOLS, state))
}
fn tagged(c: &Ctx<'_>, (n, symbolic): Tagged) -> Value {
    if symbolic { Value::Expr(c.core.integer(n)) } else { Value::int(n) }
}

pub fn query(c: &Ctx<'_>, state: &Handle, name: &str) -> Result<Value> {
    // Only pure engine work under the guard; allocation/host conversion follows.
    let mut state = state.lock().map_err(poisoned)?;
    Ok(match name {
        "prufer_repr" => Value::List(state.prufer().into_iter().map(|n| tagged(c, (n, true))).collect()),
        "tree_repr" => Value::List(state.tree().into_iter().map(|e| Value::List(e.into_iter().map(|n| tagged(c, n)).collect())).collect()),
        "nodes" => tagged(c, (state.nodes, state.tree_given)),
        "rank" | "size" => {
            let symbolic = state.nodes > 2;
            let n = if name == "rank" { state.rank() } else { state.size() };
            if symbolic { s::integer(c, n) } else { s::big(n) }
        }
        _ => return Err(s::type_error(format!("unknown Prufer state field: {name}"))),
    })
}
pub static NEW: Op = Op::function(
    "_slim_cb1_prufer_new", "sympy_bela.ext._slim_cb1._slim_cb1_prufer_new",
    &[pos("items", Ty::Any)], Ty::Any,
    |c, a| Ok(Value::Shared(new(c, &a.value(0))?.object())),
).borrow_objects();
pub static QUERY: Op = Op::function(
    "_slim_cb1_prufer_query", "sympy_bela.ext._slim_cb1._slim_cb1_prufer_query",
    &[pos("state", Ty::Any), pos("name", Ty::Str)], Ty::Any,
    |c, a| {
        let state = c.host.shared_object(&a.value(0))?.and_then(|object| object.typed::<State>())
            .ok_or_else(|| s::type_error("expected Prufer state"))?;
        query(c, &state, &c.string(&a.value(1), "name")?)
    },
);
crate::register_ops! { NEW, QUERY, }
