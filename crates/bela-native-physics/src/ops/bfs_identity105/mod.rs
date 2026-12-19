//! Breadth-first scalar-circuit discovery over genuine gate identity objects.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter, set, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use std::collections::VecDeque;
const HOME: &str = "sympy.physics.quantum.identitysearch";
enum Queue {
    Native(VecDeque<Value>),
    Hosted(Value),
}
fn length(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let function = base::global_value(c, HOME, "len", Value::Builtin("_bfs_len105"))?;
    if matches!(function, Value::Builtin("_bfs_len105")) {
        Ok(Value::int(slot::len(c, value)? as i64))
    } else {
        base::construct(c, &function, vec![value.clone()], vec![])
    }
}
fn function(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Builtin(name))
}
fn invoke(c: &Ctx<'_>, function: Value, default: &'static str, args: Vec<Value>) -> Result<Value> {
    if matches!(function, Value::Builtin(name) if name == default || (name == "is_scalar_matrix" && default == "is_scalar_nonsparse_matrix"))
    {
        let op = crate::ops::find(default).expect("shared identity predicate");
        op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
    } else {
        base::construct(c, &function, args, vec![])
    }
}
fn identity(c: &Ctx<'_>, class: Value, circuit: &Value) -> Result<Value> {
    let values = iter::items(c, circuit)?;
    if !c.host.exports_containers()
        && let Value::Class(name) = &class
        && let Some(role) =
            bela_physics::quantum::QRole::from_name(name.rsplit('.').next().unwrap_or(name))
        && let Some(class) = bela_physics::quantum::registry::builtin(role)
    {
        return Ok(Value::Expr(
            c.core.q_new(
                &class,
                values
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
        ));
    }
    base::construct(c, &class, values, vec![])
}
fn bfs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let gates = a.value(0);
    let mut depth = a.value(2);
    if c.host.same_object(&depth, &Value::None)
        || c.truthy(&c.host.rich_compare("<=", &depth, &Value::int(0))?)?
    {
        depth = length(c, &gates)?;
    }
    let constructor = base::global_value(c, HOME, "deque", Value::Builtin("_bfs_deque105"))?;
    let empty = Value::Tuple(vec![]);
    let mut queue = if matches!(constructor, Value::Builtin("_bfs_deque105")) {
        Queue::Native(VecDeque::from([empty]))
    } else {
        Queue::Hosted(base::construct(
            c,
            &constructor,
            vec![Value::List(vec![empty])],
            vec![],
        )?)
    };
    let constructor = base::global_value(c, HOME, "set", Value::Builtin("_bfs_set105"))?;
    let ids = if matches!(constructor, Value::Builtin("_bfs_set105")) {
        Value::Shared(set::new(c, set::Flavor::Set)?.object())
    } else {
        base::construct(c, &constructor, vec![], vec![])?
    };
    loop {
        let size = match &queue {
            Queue::Native(values) => Value::int(values.len() as i64),
            Queue::Hosted(value) => length(c, value)?,
        };
        if !c.truthy(&c.host.rich_compare(">", &size, &Value::int(0))?)? {
            break;
        }
        let current = match &mut queue {
            Queue::Native(values) => values.pop_front().expect("nonempty queue"),
            Queue::Hosted(value) => attr::call(c, value, "popleft", vec![])?,
        };
        let iterator = iter::of(c, &gates)?;
        while let Some(gate) = c.host.next_object(&iterator)? {
            let circuit =
                crate::raw_ops::binary(c, crate::Arith::Add, &current, &Value::Tuple(vec![gate]))?;
            let predicate = function(c, "is_reducible")?;
            let end = length(c, &circuit)?;
            let reducible = invoke(
                c,
                predicate,
                "is_reducible",
                vec![circuit.clone(), a.value(1), Value::int(1), end],
            )?;
            let scalar = invoke(
                c,
                function(c, "is_scalar_matrix")?,
                "is_scalar_nonsparse_matrix",
                vec![circuit.clone(), a.value(1), a.value(3)],
            )?;
            let insert = if c.truthy(&scalar)? {
                let degenerate = invoke(
                    c,
                    function(c, "is_degenerate")?,
                    "is_degenerate",
                    vec![ids.clone(), circuit.clone()],
                )?;
                !c.truthy(&degenerate)? && !c.truthy(&reducible)?
            } else {
                false
            };
            if insert {
                let native_set = if !c.host.exports_containers() {
                    set::of(&ids)
                } else {
                    None
                };
                let add = if native_set.is_none() {
                    Some(attr::get(c, &ids, "add")?)
                } else {
                    None
                };
                let class = base::global_value(
                    c,
                    HOME,
                    "GateIdentity",
                    Value::Class("GateIdentity".into()),
                )?;
                let value = identity(c, class, &circuit)?;
                if let Some(state) = native_set {
                    set::add(c, &state, value)?;
                } else {
                    base::construct(c, &add.expect("captured add"), vec![value], vec![])?;
                }
            } else if c.truthy(&c.host.rich_compare("<", &length(c, &circuit)?, &depth)?)?
                && !c.truthy(&reducible)?
            {
                match &mut queue {
                    Queue::Native(values) => values.push_back(circuit),
                    Queue::Hosted(value) => {
                        attr::call(c, value, "append", vec![circuit])?;
                    }
                }
            }
        }
    }
    // The closed C transport carries set values by their items; the runtime
    // retains its actual set object (including a constructor's subclass).
    if !c.host.exports_containers()
        && let Some(state) = set::of(&ids)
    {
        return Ok(Value::Set(set::items(c, &state)?));
    }
    Ok(ids)
}
pub static BFS_IDENTITY_SEARCH: Op = Op::function(
    "bfs_identity_search",
    "sympy.physics.quantum.identitysearch.bfs_identity_search",
    &[
        pos("gate_list", Ty::Any),
        pos("nqubits", Ty::Any),
        opt("max_depth", Ty::Any, Lit::None),
        opt("identity_only", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    bfs,
)
.borrow_objects();
crate::register_ops! { BFS_IDENTITY_SEARCH }
