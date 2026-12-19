//! Feedback and MIMO parallel evaluation through live source protocols.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use super::control_doit48::{evaluate, matching};
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Node;
use bela_physics::control::ControlClass as C;
const HOME: &str = "sympy.physics.control.lti";

/// Source global lookup, preserving runtime replacements.
fn global(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Class(name.into()))
}
/// Public fields on immutable default control nodes, or live hosted attributes.
pub fn field(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if !c.host.runtime_mapping_keys()
        && let Value::Expr(node) = value
    {
        match node.node() {
            Node::Compound(bela_physics::control::head::TRANSFER_FUNCTION | bela_physics::control::head::PID_CONTROLLER, _)
                if matches!(name, "num" | "den" | "var") =>
            {
                let (num, den, var) = c.core.control_tf_parts(node)?;
                return Ok(Value::Expr(
                    match name {
                        "num" => num,
                        "den" => den,
                        _ => var,
                    }
                    .clone(),
                ));
            }
            Node::Compound(bela_physics::control::head::TRANSFER_FUNCTION_MATRIX, _)
                if name == "_expr_mat" =>
            {
                return Ok(Value::Expr(c.core.control_matrix_of(node)?));
            }
            Node::Compound(bela_physics::control::head::STATE_SPACE, _)
                if matches!(name, "A" | "B" | "C" | "D") =>
            {
                let i = match name {
                    "A" => 0,
                    "B" => 1,
                    "C" => 2,
                    _ => 3,
                };
                return Ok(Value::Expr(node.args()[i].clone()));
            }
            _ => {}
        }
    }
    attr::get(c, value, name)
}
/// Typed default control construction; no coercion of hosted overrides.
fn construct(c: &Ctx<'_>, class: &Value, kind: C, args: Vec<Value>) -> Result<Value> {
    if !c.host.runtime_mapping_keys()
        && matches!(class, Value::Class(name) if name.as_ref() == kind.name())
    {
        let args = args
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.control_new(kind, args)?));
    }
    base::construct(c, class, args, vec![])
}
/// Consume a source iterable in order without sorting or deduplicating it.
fn collect(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let it = iter::of(c, value)?;
    let mut out = vec![];
    while let Some(v) = c.host.next_item(&it)? {
        out.push(v)
    }
    Ok(out)
}
/// Source tail slicing retains custom sequence/index protocols.
fn tail(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    slot::get_item(
        c,
        value,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(1),
            stop: Value::None,
            step: Value::None,
            original: None,
        })),
    )
}
/// Rewrite only after invoking the component's live default evaluation body.
fn rewrite(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let v = evaluate(c, value)?;
    let method = attr::get(c, &v, "rewrite")?;
    let class = global(c, "StateSpace")?;
    base::construct(c, &method, vec![class], vec![])
}
/// Multiply left to right, preserving intermediate overloaded operations.
fn mul(c: &Ctx<'_>, values: &[Value]) -> Result<Value> {
    let mut v = values[0].clone();
    for rhs in &values[1..] {
        v = raw_ops::binary(c, Arith::Mul, &v, rhs)?;
    }
    Ok(v)
}
/// Source identity-matrix constructor, including a live eye override.
fn eye(c: &Ctx<'_>, receiver: &Value, dimension: &str) -> Result<Value> {
    let f = global(c, "eye")?;
    let value = attr::get(c, receiver, dimension)?;
    if !c.host.runtime_mapping_keys() && matches!(&f, Value::Class(name) if name.as_ref() == "eye")
    {
        let op = crate::find("eye").expect("shared eye");
        return op.run(
            c,
            &crate::bind(op, vec![value], Vec::<(String, Value)>::new())?,
        );
    }
    base::construct(c, &f, vec![value], vec![])
}
/// Matrix stack method lookup happens before evaluating its arguments.
fn stack_method(c: &Ctx<'_>, name: &str) -> Result<Value> {
    attr::get(c, &global(c, "Matrix")?, name)
}
/// The MIMO state branch differs from SISO Parallel's component call order.
fn mimo(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    if let Some(v) = matching(c, &receiver, C::MIMOParallel)? {
        return Ok(v);
    }
    if c.truthy(&attr::get(c, &receiver, "_is_parallel_StateSpace")?)? {
        let args = attr::get(c, &receiver, "args")?;
        let mut result = slot::get_item(c, &args, &Value::int(0))?;
        if !c.host.instance_of(&result, &global(c, "StateSpace")?)? {
            result = rewrite(c, &result)?;
        }
        let rest = tail(c, &attr::get(c, &receiver, "args")?)?;
        let it = iter::of(c, &rest)?;
        while let Some(arg) = c.host.next_item(&it)? {
            let arg = if !c.host.instance_of(&arg, &global(c, "StateSpace")?)? {
                rewrite(c, &arg)?
            } else {
                evaluate(c, &arg)?
            };
            result = if let Some(v) = c.host.inplace_operator("+", &result, &arg)? {
                v
            } else {
                raw_ops::binary(c, Arith::Add, &result, &arg)?
            };
        }
        return Ok(result);
    }
    let it = iter::of(c, &attr::get(c, &receiver, "args")?)?;
    let add = global(c, "MatAdd")?;
    let mut matrices = vec![];
    while let Some(arg) = c.host.next_item(&it)? {
        let value = (|| {
            let v = evaluate(c, &arg)?;
            field(c, &v, "_expr_mat")
        })();
        matrices.push(value.map_err(|e| {
            if crate::error::exception_class(&e) == Some("StopIteration") {
                bela_core::Error::Runtime("generator raised StopIteration".into()).into()
            } else {
                e
            }
        })?);
    }
    let result = if !c.host.runtime_mapping_keys()
        && matches!(&add, Value::Class(name) if name.as_ref() == "MatAdd")
    {
        let values = matrices
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Value::Expr(bela_matrices::expressions::matadd::new_evaluated(
            c.core, values,
        )?)
    } else {
        base::construct(
            c,
            &add,
            matrices,
            vec![("evaluate".into(), Value::Bool(true))],
        )?
    };
    let class = global(c, "TransferFunctionMatrix")?;
    if !c.host.runtime_mapping_keys()
        && matches!(&class, Value::Class(name) if name.as_ref() == "TransferFunctionMatrix")
    {
        let var = attr::get(c, &receiver, "var")?;
        let op = &super::tfm_from36::FROM_MATRIX;
        return op.run(
            c,
            &crate::bind(op, vec![class, result, var], Vec::<(String, Value)>::new())?,
        );
    }
    let method = attr::get(c, &class, "from_Matrix")?;
    let var = attr::get(c, &receiver, "var")?;
    base::construct(c, &method, vec![result, var], vec![])
}
/// Source feedback state-space block assembly, with repeated live sign reads.
pub fn state_feedback(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let sys1 = rewrite(c, &attr::get(c, receiver, "sys1")?)?;
    let sys2 = rewrite(c, &attr::get(c, receiver, "sys2")?)?;
    let a1 = field(c, &sys1, "A")?;
    let b1 = field(c, &sys1, "B")?;
    let c1 = field(c, &sys1, "C")?;
    let d1 = field(c, &sys1, "D")?;
    let a2 = field(c, &sys2, "A")?;
    let b2 = field(c, &sys2, "B")?;
    let c2 = field(c, &sys2, "C")?;
    let d2 = field(c, &sys2, "D")?;
    let inputs = eye(c, receiver, "num_inputs")?;
    let outputs = eye(c, receiver, "num_outputs")?;
    let sign = attr::get(c, receiver, "sign")?;
    let product = mul(c, &[sign, d2.clone(), d1.clone()])?;
    let f = raw_ops::binary(c, Arith::Sub, &inputs, &product)?;
    let e = attr::call(c, &f, "inv", vec![])?;
    let ed2 = raw_ops::binary(c, Arith::Mul, &e, &d2)?;
    let ec2 = raw_ops::binary(c, Arith::Mul, &e, &c2)?;
    let sign = attr::get(c, receiver, "sign")?;
    let p = mul(c, &[sign, d1.clone(), ed2.clone()])?;
    let t1 = raw_ops::binary(c, Arith::Add, &outputs, &p)?;
    let sign = attr::get(c, receiver, "sign")?;
    let p = mul(c, &[sign, ed2.clone(), d1.clone()])?;
    let t2 = raw_ops::binary(c, Arith::Add, &inputs, &p)?;
    let vstack = stack_method(c, "vstack")?;
    let hstack = stack_method(c, "hstack")?;
    let sign = attr::get(c, receiver, "sign")?;
    let p = mul(c, &[sign, b1.clone(), ed2.clone(), c1.clone()])?;
    let left = raw_ops::binary(c, Arith::Add, &a1, &p)?;
    let sign = attr::get(c, receiver, "sign")?;
    let right = mul(c, &[sign, b1.clone(), ec2.clone()])?;
    let upper = base::construct(c, &hstack, vec![left, right], vec![])?;
    let hstack = stack_method(c, "hstack")?;
    let left = mul(c, &[b2.clone(), t1.clone(), c1.clone()])?;
    let sign = attr::get(c, receiver, "sign")?;
    let p = mul(c, &[sign, b2.clone(), d1.clone(), ec2.clone()])?;
    let right = raw_ops::binary(c, Arith::Add, &a2, &p)?;
    let lower = base::construct(c, &hstack, vec![left, right], vec![])?;
    let a = base::construct(c, &vstack, vec![upper, lower], vec![])?;
    let vstack = stack_method(c, "vstack")?;
    let upper = raw_ops::binary(c, Arith::Mul, &b1, &t2)?;
    let lower = mul(c, &[b2, d1.clone(), t2.clone()])?;
    let b = base::construct(c, &vstack, vec![upper, lower], vec![])?;
    let hstack = stack_method(c, "hstack")?;
    let left = raw_ops::binary(c, Arith::Mul, &t1, &c1)?;
    let sign = attr::get(c, receiver, "sign")?;
    let right = mul(c, &[sign, d1.clone(), ec2])?;
    let cmat = base::construct(c, &hstack, vec![left, right], vec![])?;
    let d = raw_ops::binary(c, Arith::Mul, &d1, &t2)?;
    let class = global(c, "StateSpace")?;
    construct(c, &class, C::StateSpace, vec![a, b, cmat, d])
}
fn feedback(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    if let Some(mut value) = matching(c, &receiver, C::Feedback)? {
        if matches!(&value,Value::Expr(e) if matches!(e.node(),Node::Compound(bela_physics::control::head::STATE_SPACE,_)))
        {
            return Ok(value);
        }
        if c.truthy(&a.value(1))?
            && let Value::Expr(node) = &value
        {
            value = Value::Expr(c.core.control_tf_cancel(node)?);
        }
        if c.truthy(&a.value(2))?
            && let Value::Expr(node) = &value
        {
            value = Value::Expr(c.core.control_tf_expand(node)?);
        }
        return Ok(value);
    }
    if c.truthy(&attr::get(c, &receiver, "is_StateSpace_object")?)? {
        return state_feedback(c, &receiver);
    }
    let sys1 = attr::get(c, &receiver, "sys1")?;
    let args = if c.host.instance_of(&sys1, &global(c, "Series")?)? {
        collect(c, &attr::get(c, &attr::get(c, &receiver, "sys1")?, "args")?)?
    } else {
        vec![attr::get(c, &receiver, "sys1")?]
    };
    let numerator = evaluate(c, &attr::get(c, &receiver, "sys1")?)?;
    let tf = global(c, "TransferFunction")?;
    let var = field(c, &attr::get(c, &receiver, "sys1")?, "var")?;
    let unit = construct(
        c,
        &tf,
        C::TransferFunction,
        vec![Value::int(1), Value::int(1), var],
    )?;
    let sign = attr::get(c, &receiver, "sign")?;
    let equal = c.host.rich_compare("==", &sign, &Value::int(-1))?;
    let negative = !c.truthy(&equal)?;
    let parallel = global(c, "Parallel")?;
    let series = global(c, "Series")?;
    let sys2 = attr::get(c, &receiver, "sys2")?;
    let mut components = vec![sys2];
    components.extend(args);
    let mut series = construct(c, &series, C::Series, components)?;
    if negative {
        series = raw_ops::negate(c, &series)?;
    }
    let denominator = construct(c, &parallel, C::Parallel, vec![unit, series])?;
    let denominator = evaluate(c, &denominator)?;
    let tf = global(c, "TransferFunction")?;
    let num = raw_ops::binary(
        c,
        Arith::Mul,
        &field(c, &numerator, "num")?,
        &field(c, &denominator, "den")?,
    )?;
    let den = raw_ops::binary(
        c,
        Arith::Mul,
        &field(c, &numerator, "den")?,
        &field(c, &denominator, "num")?,
    )?;
    let var = field(c, &numerator, "var")?;
    let mut result = construct(c, &tf, C::TransferFunction, vec![num, den, var])?;
    if c.truthy(&a.value(1))? {
        result = attr::call(c, &result, "simplify", vec![])?;
    }
    if c.truthy(&a.value(2))? {
        result = attr::call(c, &result, "expand", vec![])?;
    }
    Ok(result)
}
pub static FEEDBACK: Op = Op::method(
    "Feedback.doit",
    "sympy.physics.control.lti.Feedback.doit",
    "Feedback",
    &[
        pos("self", Ty::Any),
        opt("cancel", Ty::Any, Lit::Bool(false)),
        opt("expand", Ty::Any, Lit::Bool(false)),
        varkw("hints"),
    ],
    Ty::Any,
    feedback,
)
.borrow_objects();
pub static MIMO: Op = Op::method(
    "MIMOParallel.doit",
    "sympy.physics.control.lti.MIMOParallel.doit",
    "MIMOParallel",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    mimo,
)
.borrow_objects();
crate::register_ops! {FEEDBACK,MIMO}
