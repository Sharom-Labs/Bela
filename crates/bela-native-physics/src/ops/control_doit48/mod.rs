//! SISO series/parallel evaluation over live source fields and constructors.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
const HOME: &str = "sympy.physics.control.lti";

/// Resolve each constructor when the source does, retaining module overrides.
fn global(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Class(name.into()))
}
/// The default native Add/Mul math bodies; hosted constructors stay virtual.
fn arithmetic(c: &Ctx<'_>, class: &Value, values: Vec<Value>, product: bool) -> Result<Value> {
    if !c.host.runtime_mapping_keys()
        && matches!(class, Value::Class(name) if name.as_ref() == if product {"Mul"} else {"Add"})
    {
        let args = values
            .iter()
            .map(|value| c.sympify_expr(value))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(if product {
            c.core.mul(args)?
        } else {
            c.core.add(args)?
        }));
    }
    let kwargs = if product {
        vec![("evaluate".into(), Value::Bool(true))]
    } else {
        vec![]
    };
    base::construct(c, class, values, kwargs)
}
/// Evaluate a component once, with no forwarding of the unused hints mapping.
pub fn evaluate(c: &Ctx<'_>, arg: &Value) -> Result<Value> {
    if let Some(value) = native(c, arg)? {
        return Ok(value);
    }
    attr::call(c, arg, "doit", vec![])
}
/// An operation's native fast path must not silently accept another receiver.
pub fn matching(
    c: &Ctx<'_>,
    receiver: &Value,
    expected: bela_physics::control::ControlClass,
) -> Result<Option<Value>> {
    if let Value::Expr(node) = receiver
        && bela_physics::control::ControlClass::of_expr(node) == Some(expected)
    {
        return native(c, receiver);
    }
    Ok(None)
}
/// Consume a source generator lazily after its constructor has been loaded.
fn fields(c: &Ctx<'_>, iterator: &Value, field: &str) -> Result<Vec<Value>> {
    let mut values = vec![];
    while let Some(arg) = c.host.next_item(iterator)? {
        let value = (|| -> Result<Value> {
            let evaluated = evaluate(c, &arg)?;
            Ok(if field == "to_expr" {
                attr::call(c, &evaluated, field, vec![])?
            } else if !c.host.runtime_mapping_keys()
                && let Value::Expr(node) = &evaluated
                && matches!(
                    node.node(),
                    bela_core::Node::Compound(
                        bela_physics::control::head::TRANSFER_FUNCTION | bela_physics::control::head::PID_CONTROLLER,
                        _
                    )
                )
            {
                // Native immutable TF nodes expose these default fields in the
                // existing control kernel, without a Python property descriptor.
                let (num, den, _) = c.core.control_tf_parts(node)?;
                Value::Expr(if field == "num" {
                    num.clone()
                } else {
                    den.clone()
                })
            } else {
                attr::get(c, &evaluated, field)?
            })
        })()
        .map_err(|error| {
            if crate::error::exception_class(&error) == Some("StopIteration") {
                bela_core::Error::Runtime("generator raised StopIteration".into()).into()
            } else {
                error
            }
        })?;
        values.push(value);
    }
    Ok(values)
}
/// Native immutable control nodes already have the full default math kernel.
fn native(c: &Ctx<'_>, receiver: &Value) -> Result<Option<Value>> {
    if !c.host.runtime_mapping_keys()
        && let Value::Expr(node) = receiver
        && matches!(
            node.node(),
            bela_core::Node::Compound(bela_core::Compound::Ext(bela_core::ext::ExtHead { family: bela_core::ext::families::CONTROL, .. }), _)
        )
    {
        return Ok(Some(Value::Expr(c.core.control_doit(node)?)));
    }
    Ok(None)
}
/// Convert only non-StateSpace components through their live rewrite method.
fn realize(c: &Ctx<'_>, arg: Value, series: bool) -> Result<Value> {
    if c.host.instance_of(&arg, &global(c, "StateSpace")?)? {
        return Ok(arg);
    }
    let result = if series { evaluate(c, &arg)? } else { arg };
    attr::call(c, &result, "rewrite", vec![global(c, "StateSpace")?])
}
fn connection(c: &Ctx<'_>, a: &Args, series: bool) -> Result<Value> {
    let receiver = a.value(0);
    use bela_physics::control::ControlClass;
    if let Some(value) = matching(
        c,
        &receiver,
        if series {
            ControlClass::Series
        } else {
            ControlClass::Parallel
        },
    )? {
        return Ok(value);
    }
    let state = attr::get(
        c,
        &receiver,
        if series {
            "_is_series_StateSpace"
        } else {
            "_is_parallel_StateSpace"
        },
    )?;
    if c.truthy(&state)? {
        let args = attr::get(c, &receiver, "args")?;
        let first = slot::get_item(c, &args, &Value::int(0))?;
        let mut result = if series { first } else { evaluate(c, &first)? };
        result = realize(c, result, series)?;
        let args = attr::get(c, &receiver, "args")?;
        let rest = slot::get_item(
            c,
            &args,
            &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                start: Value::int(1),
                stop: Value::None,
                step: Value::None,
                original: None,
            })),
        )?;
        let iterator = iter::of(c, &rest)?;
        while let Some(arg) = c.host.next_item(&iterator)? {
            let is_state = c.host.instance_of(&arg, &global(c, "StateSpace")?)?;
            let mut arg = if !is_state {
                let evaluated = evaluate(c, &arg)?;
                attr::call(c, &evaluated, "rewrite", vec![global(c, "StateSpace")?])?
            } else if series {
                evaluate(c, &arg)?
            } else {
                arg
            };
            if series {
                arg = evaluate(c, &arg)?;
                result = raw_ops::binary(c, Arith::Mul, &arg, &result)?;
            } else {
                result = if let Some(value) = c.host.inplace_operator("+", &result, &arg)? {
                    value
                } else {
                    raw_ops::binary(c, Arith::Add, &result, &arg)?
                };
            }
        }
        // Verified source bug: Series returns inside the loop, losing every
        // component after the second and falling through for a single input.
        return Ok(result);
    }
    let (num, den) = if series {
        let nums = iter::of(c, &attr::get(c, &receiver, "args")?)?;
        let dens = iter::of(c, &attr::get(c, &receiver, "args")?)?;
        let mul = global(c, "Mul")?;
        let values = fields(c, &nums, "num")?;
        let numerator = arithmetic(c, &mul, values, true)?;
        let mul = global(c, "Mul")?;
        let values = fields(c, &dens, "den")?;
        let denominator = arithmetic(c, &mul, values, true)?;
        (numerator, denominator)
    } else {
        let args = iter::of(c, &attr::get(c, &receiver, "args")?)?;
        let add = global(c, "Add")?;
        let values = fields(c, &args, "to_expr")?;
        let sum = arithmetic(c, &add, values, false)?;
        let parts = attr::call(c, &sum, "as_numer_denom", vec![])?;
        (
            slot::get_item(c, &parts, &Value::int(0))?,
            slot::get_item(c, &parts, &Value::int(1))?,
        )
    };
    let class = global(c, "TransferFunction")?;
    let variable = attr::get(c, &receiver, "var")?;
    super::control_factories7::finish(c, &class, num, den, variable)
}
pub static SERIES: Op = Op::method(
    "Series.doit",
    "sympy.physics.control.lti.Series.doit",
    "Series",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    |c, a| connection(c, a, true),
)
.borrow_objects();
pub static PARALLEL: Op = Op::method(
    "Parallel.doit",
    "sympy.physics.control.lti.Parallel.doit",
    "Parallel",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    |c, a| connection(c, a, false),
)
.borrow_objects();
crate::register_ops! {SERIES,PARALLEL}
