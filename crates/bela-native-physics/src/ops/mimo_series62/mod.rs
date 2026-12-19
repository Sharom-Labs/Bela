//! MIMO series evaluation, including the source's contextual lazy generator.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, dict, generator, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
const HOME: &str = "sympy.physics.control.lti";

/// Resolve source constructors and helpers at their actual evaluation point.
fn global(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Class(name.into()))
}
/// Read an iterator under the drawing host, including contextual native frames.
fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    // Matrix instances can carry live subs overrides even when their
    // underlying mathematical value is immutable. Do not project them.
    crate::with_iter_host(c.host, || c.host.next_object(iterator))
}
/// Consume only when the source unpacks a generator or helper result.
fn collect(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let iterator = iter::of(c, value)?;
    let mut values = vec![];
    while let Some(value) = next(c, &iterator)? {
        values.push(value);
    }
    Ok(values)
}
/// Existing default substitution kernel; actual runtime matrix methods stay live.
fn subs(c: &Ctx<'_>, value: &Value, mapping: Value) -> Result<Value> {
    attr::call(c, value, "subs", vec![mapping])
}
/// The private source helper, shared by both adapters rather than PyO3 math.
fn dummify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mapping = dict::new(dict::Flavor::Dict);
    let mut values = vec![];
    let iterator = iter::of(c, &a.value(0))?;
    while let Some(arg) = next(c, &iterator)? {
        let dummy = base::global_value(c, HOME, "Dummy", Value::Builtin("_mimo_dummy62"))?;
        let dummy = if matches!(dummy, Value::Builtin("_mimo_dummy62")) {
            Value::Expr(c.core.dummy(None, &[], None)?)
        } else {
            base::construct(c, &dummy, vec![], vec![])?
        };
        dict::set_item(c, &mapping, dummy.clone(), a.value(1))?;
        let substitution = dict::new(dict::Flavor::Dict);
        dict::set_item(c, &substitution, a.value(1), dummy)?;
        values.push(subs(c, &arg, Value::Shared(substitution.object()))?);
    }
    Ok(Value::Tuple(vec![
        Value::List(values),
        Value::Shared(mapping.object()),
    ]))
}
/// Convert non-StateSpace components only after their live evaluation method.
fn rewrite(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let value = super::control_doit48::evaluate(c, value)?;
    let method = attr::get(c, &value, "rewrite")?;
    let class = global(c, "StateSpace")?;
    base::construct(c, &method, vec![class], vec![])
}
/// StateSpace multiplication reverses the source's component order.
fn state(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let args = attr::get(c, receiver, "args")?;
    let mut result = slot::get_item(c, &args, &Value::int(0))?;
    if !c.host.instance_of(&result, &global(c, "StateSpace")?)? {
        result = rewrite(c, &result)?;
    }
    let rest = slot::get_item(
        c,
        &attr::get(c, receiver, "args")?,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(1),
            stop: Value::None,
            step: Value::None,
            original: None,
        })),
    )?;
    let iterator = iter::of(c, &rest)?;
    while let Some(arg) = next(c, &iterator)? {
        let arg = if !c.host.instance_of(&arg, &global(c, "StateSpace")?)? {
            rewrite(c, &arg)?
        } else {
            super::control_doit48::evaluate(c, &arg)?
        };
        result = raw_ops::binary(c, Arith::Mul, &arg, &result)?;
    }
    Ok(result)
}
/// Unpack after MatMul is loaded; its live runtime replacement remains callable.
fn product(c: &Ctx<'_>, arguments: &Value) -> Result<Value> {
    let function = global(c, "MatMul")?;
    let args = collect(c, arguments)?;
    if !c.host.exports_containers()
        && matches!(&function, Value::Class(name) if name.as_ref() == "MatMul")
    {
        let values = args
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(
            bela_matrices::expressions::matmul::new_evaluated(c.core, values)?,
        ));
    }
    base::construct(
        c,
        &function,
        args,
        vec![("evaluate".into(), Value::Bool(true))],
    )
}
/// Resolve the classmethod before the source's repeated var property read.
fn to_matrix(c: &Ctx<'_>, receiver: &Value, matrix: Value) -> Result<Value> {
    let class = global(c, "TransferFunctionMatrix")?;
    if !c.host.exports_containers()
        && matches!(&class, Value::Class(name) if name.as_ref() == "TransferFunctionMatrix")
    {
        let var = attr::get(c, receiver, "var")?;
        let op = &super::tfm_from36::FROM_MATRIX;
        return op.run(
            c,
            &crate::bind(op, vec![class, matrix, var], Vec::<(String, Value)>::new())?,
        );
    }
    let method = attr::get(c, &class, "from_Matrix")?;
    let var = attr::get(c, receiver, "var")?;
    base::construct(c, &method, vec![matrix, var], vec![])
}
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    // Primitive immutable C models cannot override the source protocols.
    // The existing default kernel dummifies; cancel=True uses the existing
    // matrix builders without dummification, exactly as the other branch does.
    if !c.host.exports_containers()
        && let Value::Expr(node) = &receiver
        && matches!(
            node.node(),
            bela_core::Node::Compound(bela_physics::control::head::MIMO_SERIES, _)
        )
    {
        if bela_physics::control::has_state(node) {
            let value = c.core.control_state_doit(node)?;
            return super::control_state7::own(c, value);
        }
        if !c.truthy(&a.value(1))? {
            return Ok(Value::Expr(c.core.control_doit(node)?));
        }
        let mut matrices = vec![];
        for arg in node.args().iter().rev() {
            matrices.push(c.core.control_matrix_of(&c.core.doit(arg)?)?);
        }
        let product = bela_matrices::expressions::matmul::new_evaluated(c.core, matrices)?;
        let op = &super::tfm_from36::FROM_MATRIX;
        return op.run(
            c,
            &crate::bind(
                op,
                vec![
                    Value::Class("TransferFunctionMatrix".into()),
                    Value::Expr(product),
                    Value::Expr(c.core.control_var(node)?.clone()),
                ],
                Vec::<(String, Value)>::new(),
            )?,
        );
    }
    if c.truthy(&attr::get(c, &receiver, "_is_series_StateSpace")?)? {
        return state(c, &receiver);
    }
    let reversed = iter::reversed(c, &attr::get(c, &receiver, "args")?)?;
    let iterator = iter::of(c, &reversed)?;
    let arguments = generator::generator(vec![iterator], |c, locals| {
        let Some(arg) = next(c, &locals[0])? else {
            return Ok(None);
        };
        let value = (|| {
            let evaluated = super::control_doit48::evaluate(c, &arg)?;
            super::control_more50::field(c, &evaluated, "_expr_mat")
        })()
        .map_err(|error| {
            if crate::error::exception_class(&error) == Some("StopIteration") {
                Error::Runtime("generator raised StopIteration".into()).into()
            } else {
                error
            }
        })?;
        Ok(Some(value))
    });
    if c.truthy(&a.value(1))? {
        let result = product(c, &arguments)?;
        return to_matrix(c, &receiver, result);
    }
    let function = base::global_value(c, HOME, "_dummify_args", Value::Builtin("_mimo_dummify62"))?;
    let var = attr::get(c, &receiver, "var")?;
    let pair = if matches!(function, Value::Builtin("_mimo_dummify62")) {
        DUMMIFY.run(
            c,
            &crate::bind(
                &DUMMIFY,
                vec![arguments, var],
                Vec::<(String, Value)>::new(),
            )?,
        )?
    } else {
        base::construct(c, &function, vec![arguments, var], vec![])?
    };
    let unpack = c.host.unpack_iterator(&pair)?;
    let mut values = vec![];
    for _ in 0..2 {
        let Some(value) = next(c, &unpack)? else {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 2, got {})",
                values.len()
            ))
            .into());
        };
        values.push(value);
    }
    if next(c, &unpack)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    let result = product(c, &values[0])?;
    let result = to_matrix(c, &receiver, result)?;
    subs(c, &result, values[1].clone())
}
pub static MIMOSERIES_DOIT: Op = Op::method(
    "MIMOSeries.doit",
    "sympy.physics.control.lti.MIMOSeries.doit",
    "MIMOSeries",
    &[
        pos("self", Ty::Any),
        opt("cancel", Ty::Any, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    Ty::Any,
    doit,
)
.borrow_objects();
pub static DUMMIFY: Op = Op::function(
    "_dummify_args",
    "sympy.physics.control.lti._dummify_args",
    &[pos("_arg", Ty::Any), pos("var", Ty::Any)],
    Ty::Any,
    dummify,
)
.borrow_objects();
crate::register_ops! {MIMOSERIES_DOIT, DUMMIFY}
