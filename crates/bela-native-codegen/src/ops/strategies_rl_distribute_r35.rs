//! One-step distribution is a runtime constructor/callback protocol, not expansion.
use super::{strategies_core_rules_r35::local_in, strategies_core_switch_r35::global_in};
use crate::object::{attr, callable::closure_value, iter, slot};
use crate::op::{BindPolicy, Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Error;

const MODULE: &str = "sympy.strategies.rl";
pub static DISTRIBUTE: Op = Op::function(
    "rl.distribute",
    "sympy.strategies.rl.distribute",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &RULE,
            vec![a.value(0), a.value(1)],
            &["A", "B"],
            "distribute_rl",
            "distribute.<locals>.distribute_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("distribute"),
});

fn plus(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    c.host
        .binary_object("+", left, right)?
        .ok_or_else(|| Error::Unsupported("runtime distribution operands".into()).into())
}
fn slice(start: Value, stop: Value) -> Value {
    Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start,
        stop,
        step: Value::None,
        original: None,
    }))
}
pub(super) fn pair(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    unpack(c, value, 2)
}
pub(super) fn unpack(c: &Ctx<'_>, value: &Value, expected: usize) -> Result<Vec<Value>> {
    let exact = c.host.exact_unpack_items(value)?;
    let known_length = exact.is_some();
    let values = if let Some(values) = exact {
        values
    } else {
        let iterator = c.host.unpack_iterator(value)?;
        let mut values = vec![];
        // UNPACK_SEQUENCE probes at most one item beyond the expected count.
        for _ in 0..=expected {
            let Some(value) = c.host.next_object(&iterator)? else {
                break;
            };
            values.push(value);
        }
        values
    };
    if values.len() != expected {
        if values.len() > expected && !known_length {
            return Err(Error::InvalidArgument(format!(
                "too many values to unpack (expected {expected})"
            ))
            .into());
        }
        return Err(Error::Unpack {
            expected,
            got: values.len(),
        }
        .into());
    }
    Ok(values)
}
pub static RULE: Op = Op::function(
    "_StrategiesRL.distribute_rl",
    "sympy_bela._runtime.strategy_distribute_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let expr = a.value(1);
        let enumerate = global_in(c, MODULE, "enumerate", Value::Builtin("enumerate"))?;
        let args = attr::get(c, &expr, "args")?;
        let enumerated = c.host.call_kw_preserving(&enumerate, vec![args], vec![])?;
        drop(enumerate);
        let iterator = iter::of(c, &enumerated)?;
        drop(enumerated);
        while let Some(value) = c.host.next_object(&iterator)? {
            let pair = pair(c, &value)?;
            drop(value);
            let index = &pair[0];
            let isinstance = global_in(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
            let b = closure_value(c, &captures, 1, "B")?;
            let matched =
                c.host
                    .call_kw_preserving(&isinstance, vec![pair[1].clone(), b], vec![])?;
            drop(isinstance);
            let matches = c.truthy(&matched)?;
            drop(matched);
            if !matches {
                continue;
            }
            let args = attr::get(c, &expr, "args")?;
            let first = slot::get_item(c, &args, &slice(Value::None, index.clone()))?;
            let args = attr::get(c, &expr, "args")?;
            let b = slot::get_item(c, &args, index)?;
            let args = attr::get(c, &expr, "args")?;
            let after = plus(c, index, &Value::int(1))?;
            let tail = slot::get_item(c, &args, &slice(after, Value::None))?;
            let constructor_b = closure_value(c, &captures, 1, "B")?;
            let args = attr::get(c, &b, "args")?;
            let args = iter::of(c, &args)?;
            // In 3.13 a generator expression applies GET_ITER again on resume.
            let args = if c.host.cpython_minor() == 13 {
                iter::of(c, &args)?
            } else {
                args
            };
            let mut results = vec![];
            while let Some(arg) = c.host.next_object(&args)? {
                let constructor_a = closure_value(c, &captures, 0, "A")?;
                let prefix = plus(c, &first, &Value::Tuple(vec![arg]))?;
                let arguments = plus(c, &prefix, &tail)?;
                drop(prefix);
                let result = if let Some(result) = c.host.call_expanded(
                    &constructor_a,
                    vec![],
                    &arguments,
                    &Value::Dict(vec![]),
                )? {
                    result
                } else {
                    let args = crate::object::base::star_items(c, &constructor_a, &arguments)?;
                    c.host.call_kw_preserving(&constructor_a, args, vec![])?
                };
                results.push(result);
            }
            return c.host.call_kw_preserving(&constructor_b, results, vec![]);
        }
        Ok(expr)
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { DISTRIBUTE, RULE }
