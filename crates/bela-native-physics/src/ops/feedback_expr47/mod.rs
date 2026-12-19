//! Feedback expression conversion composes two live public method calls.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

fn expression(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    // Native control nodes have no host-side method descriptors. Their default
    // doit body already exists in the math kernel; virtual hosted receivers
    // still perform the two source method lookups, without coercion.
    let evaluated = if !c.host.runtime_mapping_keys()
        && let Value::Expr(node) = &receiver
        && matches!(
            node.node(),
            bela_core::Node::Compound(bela_core::Compound::Ext(bela_core::ext::ExtHead { family: bela_core::ext::families::CONTROL, .. }), _)
        ) {
        Value::Expr(c.core.control_doit(node)?)
    } else {
        attr::call(c, &receiver, "doit", vec![])?
    };
    attr::call(c, &evaluated, "to_expr", vec![])
}

pub static TO_EXPR: Op = Op::method(
    "Feedback.to_expr",
    "sympy.physics.control.lti.Feedback.to_expr",
    "Feedback",
    &[pos("self", Ty::Any)],
    Ty::Any,
    expression,
)
.borrow_objects();
crate::register_ops! {TO_EXPR}
