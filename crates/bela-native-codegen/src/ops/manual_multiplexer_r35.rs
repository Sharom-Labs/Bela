//! Ordered manual-rule selection reads live mappings without copying their items.
use super::{strategies_core_rules_r35::local_in, strategies_rl_distribute_r35::pair};
use crate::Value;
use crate::object::{attr, callable::closure_value, iter};
use crate::op::{BindPolicy, Op, Ty, pos};

const MODULE: &str = "sympy.integrals.manualintegrate";
pub static MULTIPLEXER: Op = Op::function(
    "manualintegrate.multiplexer",
    "sympy.integrals.manualintegrate.multiplexer",
    &[pos("conditions", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &RULE,
            vec![a.value(0)],
            &["conditions"],
            "multiplexer_rl",
            "multiplexer.<locals>.multiplexer_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("multiplexer"),
});

pub static RULE: Op = Op::function(
    "_ManualIntegration.multiplexer_rl",
    "sympy_bela._runtime.manual_multiplexer_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let conditions = closure_value(c, &a.value(0), 0, "conditions")?;
        let method = attr::get(c, &conditions, "items")?;
        drop(conditions);
        let items = c.host.call_kw_preserving(&method, vec![], vec![])?;
        drop(method);
        // The evaluation-stack iterator dies before the fast locals. The
        // locals are cleared in reverse order from Python 3.14 onward.
        let mut locals = [None, None];
        let key_index = usize::from(c.host.cpython_minor() >= 14);
        let rule_index = 1 - key_index;
        let iterator = iter::of(c, &items)?;
        drop(items);
        while let Some(item) = c.host.next_object(&iterator)? {
            let unpacked = pair(c, &item)?;
            drop(item);
            let mut unpacked = unpacked.into_iter();
            // STORE_FAST releases the old variables in assignment order.
            drop(locals[key_index].replace(unpacked.next().expect("unpacked predicate")));
            drop(locals[rule_index].replace(unpacked.next().expect("unpacked rule")));
            let key = locals[key_index].as_ref().expect("assigned predicate");
            let rule = locals[rule_index].as_ref().expect("assigned rule");
            let result = if c.host.cpython_minor() < 14 {
                c.host.call_with_frame_local(key, a.value(1), rule)?
            } else {
                c.host.call_kw_preserving(key, vec![a.value(1)], vec![])?
            };
            let matches = c.truthy(&result)?;
            drop(result);
            if matches {
                return c.host.call_kw_preserving(
                    locals[rule_index].as_ref().expect("assigned rule"),
                    vec![a.value(1)],
                    vec![],
                );
            }
        }
        drop(iterator);
        drop(locals);
        Ok(Value::None)
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { MULTIPLEXER, RULE }
