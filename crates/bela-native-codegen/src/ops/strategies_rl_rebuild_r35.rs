//! Rebuild delegates to live constructor/iterator protocols without sympification.
use super::strategies_core_switch_r35::global_in;
use crate::object::{attr, base};
use crate::op::{BindPolicy, Op, Ty, pos};
use crate::{Ctx, Result, Value};
const MODULE: &str = "sympy.strategies.rl";

pub static REBUILD: Op = Op::function(
    "rl.rebuild",
    "sympy.strategies.rl.rebuild",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| bela_core::recursion::nested(|| rebuild(c, a.value(0)))?,
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("rebuild"),
});
crate::register_ops! { REBUILD }

fn rebuild(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    c.host.check_runtime_signals()?;
    let atom = attr::get(c, &expr, "is_Atom")?;
    let is_atom = c.truthy(&atom)?;
    drop(atom);
    if is_atom {
        return Ok(expr);
    }
    let constructor = attr::get(c, &expr, "func")?;
    let list = global_in(c, MODULE, "list", Value::Builtin("list"))?;
    let map = global_in(c, MODULE, "map", Value::Builtin("map"))?;
    let recurse = global_in(c, MODULE, "rebuild", Value::Builtin("rl.rebuild"))?;
    let args = attr::get(c, &expr, "args")?;
    let mapped = c
        .host
        .call_kw_preserving(&map, vec![recurse, args], vec![])?;
    let listed = c.host.call_kw_preserving(&list, vec![mapped], vec![])?;
    if let Some(result) =
        c.host
            .call_expanded(&constructor, vec![], &listed, &Value::Dict(vec![]))?
    {
        return Ok(result);
    }
    base::call_star(c, &constructor, &listed, vec![])
}
