//! MIMO feedback evaluation, sharing the identical state feedback block body.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use super::control_doit48::evaluate;
use super::control_more50::{field, state_feedback};
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Node;
use bela_physics::control::TfmOp;
use bela_physics::control::has_state;
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    if !c.host.runtime_mapping_keys()
        && let Value::Expr(node) = &receiver
        && matches!(
            node.node(),
            Node::Compound(bela_physics::control::head::MIMO_FEEDBACK, _)
        )
    {
        if has_state(node) {
            return Ok(Value::Expr(c.core.control_state_doit(node)?));
        }
        let mut value = c.core.control_mimo_feedback_eval(node, false, false)?;
        if c.truthy(&a.value(1))? {
            value = c.core.control_tfm_op(&value, TfmOp::Simplify)?;
        }
        if c.truthy(&a.value(2))? {
            value = c.core.control_tfm_op(&value, TfmOp::Expand)?;
        }
        return Ok(Value::Expr(value));
    }
    if c.truthy(&attr::get(c, &receiver, "is_StateSpace_object")?)? {
        return state_feedback(c, &receiver);
    }
    let sensitivity = attr::get(c, &receiver, "sensitivity")?;
    let sys1 = evaluate(c, &attr::get(c, &receiver, "sys1")?)?;
    let matrix = raw_ops::binary(c, Arith::Mul, &sensitivity, &field(c, &sys1, "_expr_mat")?)?;
    let function = base::global_value(
        c,
        "sympy.physics.control.lti",
        "_to_TFM",
        Value::Builtin("_feedback51_tfm"),
    )?;
    let var = attr::get(c, &receiver, "var")?;
    let mut value = if matches!(function, Value::Builtin("_feedback51_tfm")) {
        let op = &super::tfm_from36::TO_TFM;
        op.run(
            c,
            &crate::bind(op, vec![matrix, var], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &function, vec![matrix, var], vec![])?
    };
    if c.truthy(&a.value(1))? {
        value = attr::call(c, &value, "simplify", vec![])?;
    }
    if c.truthy(&a.value(2))? {
        value = attr::call(c, &value, "expand", vec![])?;
    }
    Ok(value)
}
pub static DOIT: Op = Op::method(
    "MIMOFeedback.doit",
    "sympy.physics.control.lti.MIMOFeedback.doit",
    "MIMOFeedback",
    &[
        pos("self", Ty::Any),
        opt("cancel", Ty::Any, Lit::Bool(true)),
        opt("expand", Ty::Any, Lit::Bool(false)),
        varkw("hints"),
    ],
    Ty::Any,
    doit,
)
.borrow_objects();
crate::register_ops! {DOIT}
