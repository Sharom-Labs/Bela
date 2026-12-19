//! Controlled-gate evaluation follows its source's lazy all/genexpr composition.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, generator, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
pub const MODULE: &str = "sympy.physics.quantum.gate";

/// Canonical immutable quantum data, not a captured receiver profile. Runtime
/// objects always retain their own descriptors, including subclass overrides.
pub fn field(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(expression) = value
        && let Some(info) = bela_physics::quantum::registry::info(expression)
        && info.is_builtin()
        && info.is(bela_physics::quantum::QRole::CGate)
    {
        if name == "controls" {
            return Ok(Value::Tuple(
                c.core
                    .gate_controls(expression)?
                    .into_iter()
                    .map(Value::Expr)
                    .collect(),
            ));
        }
        if name == "control_value" {
            return Ok(Value::Expr(c.core.one()));
        }
    }
    attr::get(c, value, name)
}

pub static CGATE_EVAL_CONTROLS: Op = Op::method(
    "CGate.eval_controls",
    "sympy.physics.quantum.gate.CGate.eval_controls",
    "CGate",
    &[pos("self", Ty::Any), pos("qubit", Ty::Any)],
    Ty::Any,
    |c, a| {
        let all = base::global_value(c, MODULE, "all", Value::Builtin("all"))?;
        let owner = a.value(0);
        let controls = iter::of(c, &field(c, &owner, "controls")?)?;
        let values = generator::generator(vec![owner, a.value(1), controls], |c, locals| {
            let Some(bit) = c.host.next_object(&locals[2])? else {
                return Ok(None);
            };
            let op = &CONTROL_ITEM;
            let args =
                crate::bind::<String>(op, vec![locals[0].clone(), locals[1].clone(), bit], vec![])?;
            Ok(Some(op.run(c, &args)?))
        });
        if !c.host.exports_containers() && matches!(all, Value::Builtin("all")) {
            while let Some(value) = c.host.next_object(&values)? {
                if !c.truthy(&value)? {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        } else {
            c.host.call_kw_preserving(&all, vec![values], vec![])
        }
    },
)
.borrow_objects()
.runtime_class(MODULE, "CGate");

/// Source-local generator body: indexing precedes the live control-value read;
/// the equality result is yielded uninterpreted and only all decides truth.
pub static CONTROL_ITEM: Op = Op::function(
    "_cgate_controls19_item",
    "sympy.physics.quantum.gate.CGate.eval_controls.<locals>.<genexpr>",
    &[
        pos("self", Ty::Any),
        pos("qubit", Ty::Any),
        pos("bit", Ty::Any),
    ],
    Ty::Any,
    |c, a: &Args| {
        let qubit = a.value(1);
        let bit = a.value(2);
        let left = if !c.host.exports_containers()
            && let Value::Expr(expression) = &qubit
            && bela_physics::quantum::registry::info(expression)
                .is_some_and(|info| info.is_builtin())
            && let Some(result) = c.core.q_native_method(
                expression,
                "__getitem__",
                &[bela_physics::quantum::QArg::Expr(
                    c.sympify_expr(&bit)?,
                )],
                &vec![],
            ) {
            let value = result?;
            Value::Expr(value.sympified().ok_or_else(|| {
                bela_core::Error::Type("qubit indexing must return an expression".into())
            })?)
        } else {
            slot::get_item(c, &qubit, &bit)?
        };
        let right = field(c, &a.value(0), "control_value")?;
        match c.host.runtime_equal(&left, &right)? {
            Some(value) => Ok(value),
            None => Ok(Value::Bool(c.host.eq(&left, &right)?)),
        }
    },
)
.borrow_objects();

crate::register_ops! { CGATE_EVAL_CONTROLS, CONTROL_ITEM, }
