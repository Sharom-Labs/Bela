//! Associative evaluation always reconstructs with evaluation enabled.

use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};

pub static ASSOCOP_DOIT: Op = Op::method(
    "AssocOp.doit",
    "sympy.core.operations.AssocOp.doit",
    "AssocOp",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    assoc_doit,
)
.borrow_objects();

fn assoc_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let deep = match a.varkw.iter().find(|(name, _)| name == "deep") {
        Some((_, deep)) => c.truthy(deep)?,
        None => true,
    };
    let children = if matches!(value, Value::Foreign(_)) {
        c.host.borrow_attr(&value, "args")?
    } else {
        attr::get(c, &value, "args")?
    };
    let mut args = iter::items(c, &children)?;
    if deep {
        args = args
            .iter()
            .map(|arg| attr::call_kw(c, arg, "doit", vec![], a.varkw.clone()))
            .collect::<Result<Vec<_>>>()?;
    }
    if let Value::Expr(expr) = &value {
        let args = args
            .iter()
            .map(|arg| c.sympify_expr(arg))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.rebuild(expr.node(), args)?));
    }
    c.host.call_kw(
        &attr::get(c, &value, "func")?,
        args,
        vec![("evaluate".into(), Value::Bool(true))],
    )
}

crate::register_ops! { ASSOCOP_DOIT, }
