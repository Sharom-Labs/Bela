//! Identity removal preserves the source's arithmetic tests, not an any/all fold.
use super::{
    strategies_core_rules_r35::local_in, strategies_core_switch_r35::global_in,
    strategies_rl_distribute_r35::pair,
};
use crate::object::{attr, base, callable::closure_value, compare, iter, slot};
use crate::op::{BindPolicy, Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};

const MODULE: &str = "sympy.strategies.rl";
pub static RM_ID: Op = Op::function(
    "rl.rm_id",
    "sympy.strategies.rl.rm_id",
    &[
        pos("isid", Ty::Any),
        opt("new", Ty::Any, Lit::Captured(MODULE, "new")),
    ],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &RULE,
            vec![a.value(0), a.value(1)],
            &["isid", "new"],
            "ident_remove",
            "rm_id.<locals>.ident_remove",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("rm_id"),
});

fn global_call(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let function = global_in(c, MODULE, name, Value::Builtin(name))?;
    c.host.call_kw_preserving(&function, args, vec![])
}

pub static RULE: Op = Op::function(
    "_StrategiesRL.ident_remove",
    "sympy_bela._runtime.strategy_ident_remove",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let expr = a.value(1);
        let list = global_in(c, MODULE, "list", Value::Builtin("list"))?;
        let map = global_in(c, MODULE, "map", Value::Builtin("map"))?;
        let isid = closure_value(c, &captures, 0, "isid")?;
        let args = attr::get(c, &expr, "args")?;
        let mapped = c.host.call_kw_preserving(&map, vec![isid, args], vec![])?;
        drop(map);
        let ids = c.host.call_kw_preserving(&list, vec![mapped], vec![])?;
        drop(list);
        let total = global_call(c, "sum", vec![ids.clone()])?;
        let equal = compare::rich_equal(c, &total, &Value::int(0))?;
        drop(total);
        let unchanged = c.truthy(&equal)?;
        drop(equal);
        if unchanged {
            return Ok(expr);
        }
        // The second sum and the len lookup/call are both observable.
        let total = global_call(c, "sum", vec![ids.clone()])?;
        let length = global_call(c, "len", vec![ids.clone()])?;
        let unequal = compare::rich_not_equal(c, &total, &length)?;
        drop(total);
        drop(length);
        let mixed = c.truthy(&unequal)?;
        drop(unequal);
        let constructor = closure_value(c, &captures, 1, "new")?;
        let class = attr::get(c, &expr, "__class__")?;
        if !mixed {
            let args = attr::get(c, &expr, "args")?;
            let first = slot::get_item(c, &args, &Value::int(0))?;
            drop(args);
            return c
                .host
                .call_kw_preserving(&constructor, vec![class, first], vec![]);
        }
        let zip = global_in(c, MODULE, "zip", Value::Builtin("zip"))?;
        let args = attr::get(c, &expr, "args")?;
        let zipped = c
            .host
            .call_kw_preserving(&zip, vec![args, ids.clone()], vec![])?;
        drop(zip);
        let iterator = iter::of(c, &zipped)?;
        drop(zipped);
        let mut kept = vec![];
        let mut last_arg = None;
        let mut last_flag = None;
        while let Some(item) = c.host.next_object(&iterator)? {
            let unpacked = pair(c, &item)?;
            drop(item);
            let mut unpacked = unpacked.into_iter();
            drop(last_arg.replace(unpacked.next().expect("unpacked arg")));
            drop(last_flag.replace(unpacked.next().expect("unpacked flag")));
            let flag = last_flag.as_ref().expect("assigned flag");
            if !c.truthy(flag)? {
                kept.push(last_arg.as_ref().expect("assigned arg").clone());
            }
        }
        drop(iterator);
        drop(last_flag);
        drop(last_arg);
        let kept = Value::List(kept);
        if let Some(result) = c.host.call_expanded(
            &constructor,
            vec![class.clone()],
            &kept,
            &Value::Dict(vec![]),
        )? {
            return Ok(result);
        }
        let mut arguments = vec![class];
        arguments.extend(base::star_items(c, &constructor, &kept)?);
        c.host.call_kw_preserving(&constructor, arguments, vec![])
    },
)
.borrow_objects()
.cell_captures()
.source_documentation(Some("Remove identities "));
crate::register_ops! { RM_ID, RULE }
