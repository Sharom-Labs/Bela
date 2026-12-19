//! Cached unary fact keys: live runtime namespace traversal or the native registry.
use crate::object::{attr, base, iter, list, set};
use crate::op::{Op, Ty};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.assumptions.facts";

pub static GET_KNOWN_FACTS_KEYS: Op = Op::function(
    "get_known_facts_keys",
    "sympy.assumptions.facts.get_known_facts_keys",
    &[],
    Ty::Any,
    get_known_facts_keys,
)
.borrow_objects();

crate::register_ops! { GET_KNOWN_FACTS_KEYS, }

fn q(c: &Ctx<'_>) -> Result<Value> {
    c.host
        .module_namespace_value(MODULE, "Q", Value::Builtin("Q"))
}

fn get_known_facts_keys(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::tier1_assumptions::cached(c, a.op.name, || {
        if !c.host.exports_containers() {
            let values = bela_assumptions::facts::unary_preds()
                .map(|pred| Value::Expr(c.core.predicate(pred)))
                .collect();
            return Ok(Value::Shared(list::new(values).object()));
        }
        // BUILD_SET follows all six attribute reads. Q is loaded afresh at
        // each source occurrence, including after callbacks replace it.
        let excluded = ["eq", "ne", "gt", "lt", "ge", "le"]
            .iter()
            .map(|name| attr::get(c, &q(c)?, name))
            .collect::<Result<Vec<_>>>()?;
        let excluded = set::from_items(c, set::Flavor::Set, excluded)?;
        let class = attr::get(c, &q(c)?, "__class__")?;
        let dictionary = attr::get(c, &class, "__dict__")?;
        let iterator = iter::of(c, &dictionary)?;
        let mut values = Vec::new();
        loop {
            let next = match &iterator {
                Value::Iter(next) => (next.lock().map_err(crate::object::poisoned)?)()?,
                _ => c.host.next_object(&iterator)?,
            };
            let Some(name) = next else { break };
            let private = attr::call(c, &name, "startswith", vec![Value::str("__")])?;
            if c.truthy(&private)? {
                continue;
            }
            let getattr = base::global_value(c, MODULE, "getattr", Value::Builtin("getattr"))?;
            let pred = base::construct(c, &getattr, vec![q(c)?, name], vec![])?;
            if !set::contains(c, &excluded, &pred)? {
                values.push(pred);
            }
        }
        Ok(Value::Shared(list::new(values).object()))
    })
}
